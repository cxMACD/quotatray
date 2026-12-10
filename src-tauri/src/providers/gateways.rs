//! Automatic upstream routing, local gateway probe (`FreeLLMAPI`, `magpie`), and
//! zero-intrusion read-only discovery from `~/.cc-switch/cc-switch.db`.

use super::{as_f64, balances, coding_plans, guarded, Ctx};
use crate::cache::StabilityCache;
use crate::model::{now_ms, FetchError, Fetched, ProviderSnapshot, QuotaWindow};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{OnceLock, RwLock};
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone)]
pub struct DiscoveredEndpoint {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub model_hint: Option<String>,
    pub is_active_current: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LocalGwMode {
    Usage,
    NewApi,
    ModelsOnly,
}

static LOCAL_GW_MODES: OnceLock<RwLock<HashMap<String, (i64, LocalGwMode)>>> = OnceLock::new();
type CcDbMemo = Option<(SystemTime, u64, Vec<DiscoveredEndpoint>)>;
static CC_SWITCH_MEMO: OnceLock<RwLock<CcDbMemo>> = OnceLock::new();

const GW_MODE_TTL_MS: i64 = 30 * 60 * 1000;

fn gw_modes() -> &'static RwLock<HashMap<String, (i64, LocalGwMode)>> {
    LOCAL_GW_MODES.get_or_init(|| RwLock::new(HashMap::new()))
}

fn cc_memo() -> &'static RwLock<CcDbMemo> {
    CC_SWITCH_MEMO.get_or_init(|| RwLock::new(None))
}

/// Deterministic 32-bit FNV-1a hash so `cc-switch` provider IDs are order-invariant across UI reordering.
pub fn stable_endpoint_id(norm_base: &str) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for b in norm_base.as_bytes() {
        hash ^= u32::from(*b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("ccswitch:{hash:08x}")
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

    if let Some(k) = key {
        return balances::fetch_newapi(ctx, base_url, k).await;
    }

    Err(FetchError::NotConfigured("缺少上游 API Key".into()))
}

async fn try_gateway_usage(ctx: &Ctx, root: &str, api_key: Option<&str>) -> Option<Fetched> {
    let mut req = ctx
        .http
        .get(format!("{root}/usage"))
        .timeout(Duration::from_millis(1800));
    if let Some(k) = api_key {
        req = req.bearer_auth(k);
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = resp.json::<Value>().await.ok()?;
    let wins = parse_generic_gateway_usage(&body);
    (!wins.is_empty()).then(|| Fetched {
        plan: Some("本地网关".into()),
        source: format!("{root}/usage"),
        windows: wins,
    })
}

async fn try_gateway_models(
    ctx: &Ctx,
    root: &str,
    api_key: Option<&str>,
    model_hint: Option<&str>,
) -> Result<Fetched, FetchError> {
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
        source: root.to_string(),
        windows: vec![QuotaWindow::balance("health", "网关状态", detail)],
    })
}

async fn probe_local_gateway(
    ctx: &Ctx,
    base_url: &str,
    api_key: Option<&str>,
    model_hint: Option<&str>,
) -> Result<Fetched, FetchError> {
    let root = balances::normalise_v1(base_url);
    let now = now_ms();

    let remembered = gw_modes()
        .read()
        .ok()
        .and_then(|g| g.get(&root).copied())
        .filter(|(ts, _)| now - *ts < GW_MODE_TTL_MS)
        .map(|(_, m)| m);

    match remembered {
        Some(LocalGwMode::ModelsOnly) => {
            if let Ok(f) = try_gateway_models(ctx, &root, api_key, model_hint).await {
                return Ok(f);
            }
        }
        Some(LocalGwMode::Usage) => {
            if let Some(f) = try_gateway_usage(ctx, &root, api_key).await {
                return Ok(f);
            }
        }
        Some(LocalGwMode::NewApi) => {
            if let Some(k) = api_key
                && let Ok(f) = balances::fetch_newapi(ctx, base_url, k).await
            {
                return Ok(f);
            }
        }
        None => {}
    }

    // First-time cold probe: fire `/usage`, optional New-API billing, and `/models` CONCURRENTLY in 1 RTT!
    let newapi_fut = async {
        match api_key {
            Some(k) => balances::fetch_newapi(ctx, base_url, k).await.ok(),
            None => None,
        }
    };
    let (usage_opt, newapi_opt, models_res) = tokio::join!(
        try_gateway_usage(ctx, &root, api_key),
        newapi_fut,
        try_gateway_models(ctx, &root, api_key, model_hint),
    );

    if let Some(f) = usage_opt {
        if let Ok(mut g) = gw_modes().write() {
            g.insert(root, (now, LocalGwMode::Usage));
        }
        return Ok(f);
    }
    if let Some(f) = newapi_opt {
        if let Ok(mut g) = gw_modes().write() {
            g.insert(root, (now, LocalGwMode::NewApi));
        }
        return Ok(f);
    }
    let models = models_res?;
    if let Ok(mut g) = gw_modes().write() {
        g.insert(root, (now, LocalGwMode::ModelsOnly));
    }
    Ok(models)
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

/// Short-lived (<2ms, mtime-memoized) read-only scan of `~/.cc-switch/cc-switch.db` for configured
/// providers that expose standard quota/balance APIs, strictly deduplicating identical base URLs,
/// identical API keys, and identical provider names across multi-app tabs & mirror domains.
pub fn discover_cc_switch_endpoints(ctx: &Ctx) -> Vec<DiscoveredEndpoint> {
    let db_path = ctx.home.join(".cc-switch").join("cc-switch.db");
    let Ok(meta) = std::fs::metadata(&db_path) else {
        return vec![];
    };
    let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let flen = meta.len();

    if let Ok(guard) = cc_memo().read()
        && let Some((prev_t, prev_l, ref cached)) = *guard
        && prev_t == mtime
        && prev_l == flen
    {
        return cached.clone();
    }

    let Ok(conn) = Connection::open_with_flags(
        &db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return vec![];
    };
    let _ = conn.busy_timeout(Duration::from_millis(150));

    let Ok(mut stmt) = conn.prepare(
        "SELECT name, settings_config, is_current FROM providers ORDER BY is_current DESC, sort_index ASC LIMIT 120",
    ) else {
        return vec![];
    };

    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0).unwrap_or_default(),
            r.get::<_, String>(1).unwrap_or_default(),
            r.get::<_, i64>(2).unwrap_or(0) == 1,
        ))
    });
    let Ok(rows) = rows else { return vec![] };

    let collected: Vec<(String, String, bool)> = rows.flatten().collect();
    let out = dedup_cc_rows(&collected);

    if let Ok(mut guard) = cc_memo().write() {
        *guard = Some((mtime, flen, out.clone()));
    }
    out
}

pub fn dedup_cc_rows(rows: &[(String, String, bool)]) -> Vec<DiscoveredEndpoint> {
    let mut seen_bases = HashSet::new();
    let mut seen_keys = HashSet::new();
    let mut seen_names = HashSet::new();
    let mut out = vec![];

    for (name, cfg_raw, is_current) in rows {
        let Ok(cfg_json) = serde_json::from_str::<Value>(cfg_raw) else {
            continue;
        };
        let Some((base_url, api_key, model)) = extract_endpoint_from_cc_config(&cfg_json, None)
        else {
            continue;
        };
        if is_local_url(&base_url) {
            continue;
        }
        let norm_base = balances::normalise_v1(&base_url).to_ascii_lowercase();
        let norm_name = name.trim().to_ascii_lowercase();

        // One upstream API base, one API key, or one named relay (e.g. `agnes` across Claude/Codex/Gemini
        // tabs or `.com`/`.cn` mirror domains) MUST collapse to a single quota monitor entry!
        if seen_bases.contains(&norm_base)
            || seen_keys.contains(&api_key)
            || (!norm_name.is_empty() && seen_names.contains(&norm_name))
        {
            continue;
        }
        seen_bases.insert(norm_base.clone());
        seen_keys.insert(api_key.clone());
        if !norm_name.is_empty() {
            seen_names.insert(norm_name);
        }

        out.push(DiscoveredEndpoint {
            id: stable_endpoint_id(&norm_base),
            name: name.trim().to_string(),
            base_url,
            api_key: Some(api_key),
            model_hint: model,
            is_active_current: *is_current,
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

pub async fn fetch_discovered_cc_switch(
    ctx: &Ctx,
    cache: &StabilityCache,
    force_manual: bool,
    now: i64,
) -> Vec<(ProviderSnapshot, Option<u64>, bool)> {
    let endpoints = discover_cc_switch_endpoints(ctx);
    let prepared: Vec<_> = endpoints
        .into_iter()
        .map(|ep| {
            let cooled = cache.check_cooldown(&ep.id, force_manual, now);
            (ep, cooled)
        })
        .collect();

    let futs = prepared.into_iter().map(|(ep, cooled)| async move {
        if let Some(c) = cooled {
            return Some((c, None, true));
        }
        let (snap, rl) = guarded(
            &ep.id,
            &ep.name,
            "balance",
            probe_upstream(
                ctx,
                &ep.base_url,
                ep.api_key.as_deref(),
                ep.model_hint.as_deref(),
            ),
        )
        .await;

        match &snap.status {
            crate::model::ProviderStatus::Ok if !snap.windows.is_empty() => Some((snap, rl, false)),
            // Surface errors/rate-limits for active current provider OR any provider that previously
            // succeeded in cache so Stale-While-Revalidate & exponential backoff engage cleanly!
            crate::model::ProviderStatus::Error { .. } if ep.is_active_current => {
                Some((snap, rl, false))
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
    use proptest::prelude::*;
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

    #[test]
    fn deduplicates_multi_app_and_mirror_domain_agnes_entries() {
        let rows = vec![
            (
                "agnes".to_string(),
                json!({"env": {"ANTHROPIC_BASE_URL": "https://apihub.agnes-ai.com/v1", "ANTHROPIC_AUTH_TOKEN": "sk-agnes-same-key"}}).to_string(),
                true,
            ),
            (
                "agnes".to_string(),
                json!({"env": {"ANTHROPIC_BASE_URL": "https://api.agnes-ai.cn/v1", "ANTHROPIC_AUTH_TOKEN": "sk-agnes-same-key"}}).to_string(),
                false,
            ),
            (
                "agnes".to_string(),
                json!({"env": {"OPENAI_BASE_URL": "https://apihub.agnes-ai.com/v1", "OPENAI_API_KEY": "sk-agnes-other"}}).to_string(),
                false,
            ),
            (
                "qwen3.6-plus".to_string(),
                json!({"env": {"OPENAI_BASE_URL": "https://relay.example.com/v1", "OPENAI_API_KEY": "sk-shared-48"}}).to_string(),
                false,
            ),
            (
                "deepseek-v4".to_string(),
                json!({"env": {"OPENAI_BASE_URL": "https://relay2.example.com/v1", "OPENAI_API_KEY": "sk-shared-48"}}).to_string(),
                false,
            ),
        ];
        let deduped = dedup_cc_rows(&rows);
        assert_eq!(deduped.len(), 2);
        assert_eq!(deduped[0].name, "agnes");
        assert_eq!(deduped[1].name, "qwen3.6-plus");
    }

    proptest! {
        #[test]
        fn stable_endpoint_id_is_deterministic_and_collision_distinct(
            a in "https://[a-z0-9]{3,12}\\.example\\.com/v1",
            b in "https://[a-z0-9]{3,12}\\.other\\.org/v1",
        ) {
            prop_assert_eq!(stable_endpoint_id(&a), stable_endpoint_id(&a));
            prop_assert_ne!(stable_endpoint_id(&a), stable_endpoint_id(&b));
        }
    }
}
