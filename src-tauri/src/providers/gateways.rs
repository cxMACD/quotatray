//! Automatic upstream routing, local gateway probe (`FreeLLMAPI`, `magpie`), and
//! zero-intrusion read-only discovery from `~/.cc-switch/cc-switch.db`.

use super::{as_f64, balances, coding_plans, Ctx};
use crate::model::{make_snapshot, FetchError, Fetched, ProviderSnapshot, QuotaWindow};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::collections::HashSet;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct DiscoveredEndpoint {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub model_hint: Option<String>,
    pub is_active_current: bool,
}

pub fn is_local_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("://127.0.0.1")
        || lower.contains("://localhost")
        || lower.contains("://[::1]")
}

/// Routes a `(base_url, api_key)` pair found in `~/.claude/settings.json`, `~/.codex/config.toml`,
/// or `~/.cc-switch/cc-switch.db` to the matching upstream quota/balance/gateway extractor.
pub async fn probe_upstream(
    ctx: &Ctx,
    base_url: &str,
    api_key: Option<&str>,
    model_hint: Option<&str>,
) -> Result<Fetched, FetchError> {
    let lower = base_url.trim().to_ascii_lowercase();
    let key = api_key.map(str::trim).filter(|k| !k.is_empty());

    if let Some(k) = key {
        if lower.contains("bigmodel.cn") || lower.contains("z.ai") {
            return coding_plans::fetch_glm(ctx, k, Some(base_url)).await;
        }
        if lower.contains("minimaxi.com") || lower.contains("minimax.io") {
            return coding_plans::fetch_minimax(ctx, k, Some(base_url)).await;
        }
        if lower.contains("api.kimi.com/coding") {
            return coding_plans::fetch_kimi_code(ctx, Some(k)).await;
        }
        if lower.contains("api.deepseek.com") {
            return balances::fetch_deepseek(ctx, k).await;
        }
        if lower.contains("openrouter.ai") {
            return balances::fetch_openrouter(ctx, k).await;
        }
        if lower.contains("siliconflow.cn") {
            return balances::fetch_siliconflow(ctx, k, Some(base_url)).await;
        }
        if lower.contains("api.moonshot.cn") {
            return balances::fetch_moonshot(ctx, k, Some(base_url)).await;
        }
    }

    if is_local_url(&lower) {
        return probe_local_gateway(ctx, base_url, key, model_hint).await;
    }

    // Remote custom domain -> try standard New-API / One-API billing endpoints.
    if let Some(k) = key {
        return balances::fetch_newapi(ctx, base_url, k).await;
    }

    Err(FetchError::NotConfigured("缺少上游 API Key".into()))
}

async fn probe_local_gateway(
    ctx: &Ctx,
    base_url: &str,
    api_key: Option<&str>,
    model_hint: Option<&str>,
) -> Result<Fetched, FetchError> {
    let root = balances::normalise_v1(base_url);

    // 1. Try optional `/v1/usage` (documented in upstream FreeLLMAPI builds).
    let mut usage_req = ctx
        .http
        .get(format!("{root}/usage"))
        .timeout(Duration::from_secs(3));
    if let Some(k) = api_key {
        usage_req = usage_req.bearer_auth(k);
    }
    if let Ok(resp) = usage_req.send().await
        && resp.status().is_success()
        && let Ok(body) = resp.json::<Value>().await
    {
        let wins = parse_generic_gateway_usage(&body);
        if !wins.is_empty() {
            return Ok(Fetched {
                plan: Some("本地网关".into()),
                source: format!("{root}/usage"),
                windows: wins,
            });
        }
    }

    // 2. Try New-API `/v1/dashboard/billing/subscription` in case local port is a local One-API instance.
    if let Some(k) = api_key
        && let Ok(fetched) = balances::fetch_newapi(ctx, base_url, k).await
    {
        return Ok(fetched);
    }

    // 3. Fast health & model count probe on `/v1/models` (3s strict timeout).
    let started = Instant::now();
    let mut req = ctx
        .http
        .get(format!("{root}/models"))
        .timeout(Duration::from_secs(3));
    if let Some(k) = api_key {
        req = req.bearer_auth(k);
    }
    let resp = req.send().await?;
    let latency_ms = started.elapsed().as_millis();
    if !resp.status().is_success() {
        return Err(FetchError::Failed(format!(
            "本地网关 {root} 返回 HTTP {}",
            resp.status()
        )));
    }
    let body: Value = resp.json().await.unwrap_or(Value::Null);
    let model_count = body["data"].as_array().map(Vec::len).unwrap_or(0);
    let detail = match (model_count, model_hint.filter(|m| !m.is_empty())) {
        (n, Some(m)) if n > 0 => format!("在线 {latency_ms}ms · {n} 模型 · 当前 {m}"),
        (n, None) if n > 0 => format!("在线 {latency_ms}ms · {n} 模型"),
        (_, Some(m)) => format!("在线 {latency_ms}ms · {m}"),
        _ => format!("在线 {latency_ms}ms"),
    };

    Ok(Fetched {
        plan: Some("在线网关".into()),
        source: root,
        windows: vec![QuotaWindow::balance("health", "网关状态", detail)],
    })
}

pub fn parse_generic_gateway_usage(body: &Value) -> Vec<QuotaWindow> {
    let root = body.get("data").unwrap_or(body);
    let mut out = vec![];
    if let Some(pct) = root
        .get("used_percent")
        .or_else(|| root.get("usedPercent"))
        .or_else(|| root.get("percentage"))
        .and_then(as_f64)
    {
        out.push(QuotaWindow::percent("usage", "网关配额", pct));
    } else if let (Some(used), Some(limit)) = (
        root.get("used").or_else(|| root.get("total_usage")).and_then(as_f64),
        root.get("limit").or_else(|| root.get("budget")).and_then(as_f64),
    ) && limit > 0.0
    {
        out.push(
            QuotaWindow::percent("usage", "网关配额", used / limit * 100.0)
                .with_detail(Some(format!("{used:.1} / {limit:.1}"))),
        );
    }
    out
}

/// Short-lived (<10ms) read-only scan of `~/.cc-switch/cc-switch.db` for configured providers
/// that expose standard quota/balance APIs, deduplicating identical `(base_url, key)` pairs.
pub fn discover_cc_switch_endpoints(ctx: &Ctx) -> Vec<DiscoveredEndpoint> {
    let db_path = ctx.home.join(".cc-switch").join("cc-switch.db");
    if !db_path.exists() {
        return vec![];
    }
    let Ok(conn) = Connection::open_with_flags(
        &db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return vec![];
    };
    let _ = conn.busy_timeout(Duration::from_millis(150));

    let Ok(mut stmt) = conn.prepare(
        "SELECT name, settings_config, website_url, is_current FROM providers ORDER BY is_current DESC, sort_index ASC LIMIT 80",
    ) else {
        return vec![];
    };

    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0).unwrap_or_default(),
            r.get::<_, String>(1).unwrap_or_default(),
            r.get::<_, Option<String>>(2).unwrap_or(None),
            r.get::<_, i64>(3).unwrap_or(0) == 1,
        ))
    });
    let Ok(rows) = rows else { return vec![] };

    let mut seen_bases = HashSet::new();
    let mut seen_names = HashSet::new();
    let mut out = vec![];

    for row in rows.flatten() {
        let (name, cfg_raw, website, is_current) = row;
        let Ok(cfg_json) = serde_json::from_str::<Value>(&cfg_raw) else { continue };
        let Some((base_url, api_key, model)) = extract_endpoint_from_cc_config(&cfg_json, website.as_deref()) else {
            continue;
        };
        if is_local_url(&base_url) {
            continue;
        }
        let norm_base = balances::normalise_v1(&base_url).to_ascii_lowercase();
        if !seen_bases.insert(norm_base.clone()) {
            continue;
        }
        let host = norm_base
            .split("://")
            .nth(1)
            .and_then(|s| s.split('/').next())
            .unwrap_or("");
        let display_name = if seen_names.insert(name.to_ascii_lowercase()) || host.is_empty() {
            name.clone()
        } else {
            format!("{name} ({host})")
        };
        let slug: String = name
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
            .take(20)
            .collect();
        out.push(DiscoveredEndpoint {
            id: format!("ccswitch:{}:{}", out.len(), slug),
            name: display_name,
            base_url,
            api_key: Some(api_key),
            model_hint: model,
            is_active_current: is_current,
        });
        if out.len() >= 10 {
            break;
        }
    }
    out
}

pub fn extract_endpoint_from_cc_config(
    cfg: &Value,
    fallback_url: Option<&str>,
) -> Option<(String, String, Option<String>)> {
    // Claude format in cc-switch: `{"env": {"ANTHROPIC_BASE_URL": "...", "ANTHROPIC_AUTH_TOKEN": "..."}}`
    let env = cfg.get("env").unwrap_or(cfg);
    let key = env["ANTHROPIC_AUTH_TOKEN"]
        .as_str()
        .or_else(|| env["ANTHROPIC_API_KEY"].as_str())
        .or_else(|| env["OPENAI_API_KEY"].as_str())
        .or_else(|| cfg["apiKey"].as_str())
        .or_else(|| cfg["api_key"].as_str())
        .map(str::trim)
        .filter(|k| !k.is_empty())?
        .to_string();

    let base = env["ANTHROPIC_BASE_URL"]
        .as_str()
        .or_else(|| env["OPENAI_BASE_URL"].as_str())
        .or_else(|| cfg["baseUrl"].as_str())
        .or_else(|| cfg["base_url"].as_str())
        .or(fallback_url)
        .map(str::trim)
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))?
        .to_string();

    let model = env["ANTHROPIC_MODEL"]
        .as_str()
        .or_else(|| cfg["model"].as_str())
        .map(str::to_string);

    Some((base, key, model))
}

pub async fn fetch_discovered_cc_switch(ctx: &Ctx) -> Vec<(ProviderSnapshot, Option<u64>)> {
    let endpoints = tokio::task::spawn_blocking({
        let home = ctx.home.clone();
        let http = ctx.http.clone();
        move || discover_cc_switch_endpoints(&Ctx { http, home })
    })
    .await
    .unwrap_or_default();

    let futs = endpoints.into_iter().map(|ep| async move {
        let res = probe_upstream(
            ctx,
            &ep.base_url,
            ep.api_key.as_deref(),
            ep.model_hint.as_deref(),
        )
        .await;
        match res {
            Ok(fetched) if !fetched.windows.is_empty() => Some((
                make_snapshot(&ep.id, &ep.name, "balance", Ok(fetched)),
                None,
            )),
            // Only surface errors for currently active (`is_current`) cc-switch providers;
            // silently drop inactive presets whose relays disable billing endpoints.
            Err(e) if ep.is_active_current => {
                let rl = match &e {
                    FetchError::RateLimited { retry_after_secs, .. } => Some(*retry_after_secs),
                    _ => None,
                };
                Some((make_snapshot(&ep.id, &ep.name, "balance", Err(e)), rl))
            }
            _ => None,
        }
    });

    futures::future::join_all(futs)
        .await
        .into_iter()
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extracts_cc_switch_claude_and_openai_configs() {
        let c = json!({
            "env": {
                "ANTHROPIC_BASE_URL": "https://open.bigmodel.cn/api/anthropic",
                "ANTHROPIC_AUTH_TOKEN": "glm-key-123",
                "ANTHROPIC_MODEL": "glm-5"
            }
        });
        let (base, key, model) = extract_endpoint_from_cc_config(&c, None).unwrap();
        assert!(base.contains("bigmodel.cn"));
        assert_eq!(key, "glm-key-123");
        assert_eq!(model.as_deref(), Some("glm-5"));
    }

    #[test]
    fn parses_gateway_usage_variants() {
        let w = parse_generic_gateway_usage(&json!({"data": {"used": 25, "limit": 100}}));
        assert_eq!(w[0].used_percent, Some(25.0));
    }
}
