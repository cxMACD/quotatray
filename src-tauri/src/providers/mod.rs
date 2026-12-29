pub mod antigravity;
pub mod balances;
pub mod claude;
pub mod codex;
pub mod coding_plans;
pub mod copilot;
pub mod cursor;
pub mod gateways;
pub mod gemini;
pub mod qoder;
pub mod trae;
pub mod web_agents;
pub mod windsurf;
pub mod zcode_buddy;

use crate::cache::StabilityCache;
use crate::config::Config;
use crate::model::{make_snapshot, now_ms, redact_secrets, FetchError, Fetched, ProviderSnapshot};
use serde_json::Value;
use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

/// Hard per-provider watchdog ceiling so a stuck socket or DNS hang never blocks the refresh loop.
const PROVIDER_WATCHDOG_SECS: u64 = 15;

pub struct Ctx {
    pub http: reqwest::Client,
    pub home: PathBuf,
}

impl Ctx {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(12))
            // Aggressively evict idle sockets so PC sleep/wake or VPN switches never hang on dead connections.
            .pool_idle_timeout(Duration::from_secs(25))
            .tcp_keepalive(Duration::from_secs(25))
            .user_agent(concat!("QuotaTray/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("reqwest client with static config must build");
        Self {
            http,
            home: dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")),
        }
    }
}

async fn guarded<F>(
    id: &str,
    name: &str,
    category: &str,
    fut: F,
) -> (ProviderSnapshot, Option<u64>)
where
    F: Future<Output = Result<Fetched, FetchError>>,
{
    match tokio::time::timeout(Duration::from_secs(PROVIDER_WATCHDOG_SECS), fut).await {
        Ok(res) => {
            let rl = match &res {
                Err(FetchError::RateLimited { retry_after_secs, .. }) => Some(*retry_after_secs),
                _ => None,
            };
            (make_snapshot(id, name, category, res), rl)
        }
        Err(_) => (
            make_snapshot(
                id,
                name,
                category,
                Err(FetchError::Failed(format!(
                    "超过 {PROVIDER_WATCHDOG_SECS}s 看门狗时限已自动熔断"
                ))),
            ),
            None,
        ),
    }
}

pub async fn fetch_all(
    ctx: &Ctx,
    cfg: &Config,
    cache: &mut StabilityCache,
    force_manual: bool,
) -> Vec<ProviderSnapshot> {
    let enabled_set: std::collections::HashSet<&str> =
        cfg.enabled_apps.iter().map(String::as_str).collect();
    let enabled = |id: &str| enabled_set.contains(id) && !cfg.disabled.iter().any(|d| d == id);
    let now = now_ms();

    macro_rules! run_slot {
        ($id:expr, $name:expr, $cat:expr, $fut:expr) => {{
            let id = $id;
            let is_on = enabled(id);
            let cooled = if is_on {
                cache.check_cooldown(id, force_manual, now)
            } else {
                None
            };
            async move {
                if !is_on {
                    return None;
                }
                if let Some(c) = cooled {
                    return Some((c, None, true));
                }
                let (snap, rl) = guarded(id, $name, $cat, $fut).await;
                Some((snap, rl, false))
            }
        }};
    }

    let cursor_tok = cfg.cursor_token.as_deref();
    let trae_tok = cfg.trae_token.as_deref();
    let trae_reg = cfg.trae_region.as_str();
    let qoder_tok = cfg.qoder_token.as_deref();
    let qoder_reg = cfg.qoder_region.as_str();
    let cb_tok = cfg.codebuddy_token.as_deref();
    let ali_key = cfg.aliyun_api_key.clone().or_else(|| {
        cfg.accounts
            .iter()
            .find(|a| a.kind == "aliyun" || a.kind == "aliyun-coding")
            .and_then(|a| a.resolve_key())
    });

    let resolve_builtin_key = |kind: &str, envs: &[&str]| -> Option<(String, Option<String>)> {
        if let Some(acc) = cfg.accounts.iter().find(|a| a.kind == kind)
            && let Some(k) = acc.resolve_key()
        {
            return Some((k, acc.base_url.clone()));
        }
        for e in envs {
            if let Ok(v) = std::env::var(e)
                && !v.trim().is_empty()
            {
                return Some((v.trim().to_string(), None));
            }
        }
        None
    };

    let glm_cred = resolve_builtin_key("glm", &["ZHIPU_API_KEY", "GLM_API_KEY"]);
    let mm_cred = resolve_builtin_key("minimax", &["MINIMAX_API_KEY"]);
    let ds_cred = resolve_builtin_key("deepseek", &["DEEPSEEK_API_KEY"]);
    let sf_cred = resolve_builtin_key("siliconflow", &["SILICONFLOW_API_KEY"]);
    let or_cred = resolve_builtin_key("openrouter", &["OPENROUTER_API_KEY"]);

    let builtin_fut = async {
        let (
            p_ag,
            p_chatgpt,
            p_claude_web,
            p_grok,
            p_muse,
            p_claude,
            p_codex,
            p_trae,
            p_qoder,
            p_zcode,
            p_cb,
            p_cursor,
            p_windsurf,
            p_copilot,
            p_gemini,
            p_kimi,
            p_aliyun,
            p_volc,
            p_vercel,
            p_glm,
            p_mm,
            p_ds,
            p_sf,
            p_or,
        ) = tokio::join!(
            run_slot!("antigravity", "Antigravity", "ide", antigravity::fetch(ctx)),
            run_slot!("chatgpt-web", "ChatGPT & Dots", "web", web_agents::fetch_chatgpt_web(ctx)),
            run_slot!("claude-web", "Claude 网页版", "web", web_agents::fetch_claude_web()),
            run_slot!("grok-web", "Grok / Grok Bot", "web", web_agents::fetch_grok_web()),
            run_slot!("muse-web", "Meta Muse", "web", web_agents::fetch_muse_web()),
            run_slot!("claude", "Claude Code", "cli", claude::fetch(ctx)),
            run_slot!("codex", "Codex", "cli", codex::fetch(ctx)),
            run_slot!("trae", "Trae", "ide", trae::fetch(ctx, trae_tok, trae_reg)),
            run_slot!("qoder", "Qoder", "ide", qoder::fetch(ctx, qoder_tok, qoder_reg)),
            run_slot!("zcode", "ZCode", "ide", zcode_buddy::fetch_zcode(ctx)),
            run_slot!("codebuddy", "WorkBuddy", "ide", zcode_buddy::fetch_codebuddy(ctx, cb_tok)),
            run_slot!("cursor", "Cursor", "ide", cursor::fetch(ctx, cursor_tok)),
            run_slot!("windsurf", "Windsurf", "ide", windsurf::fetch(ctx)),
            run_slot!("copilot", "GitHub Copilot", "ide", copilot::fetch(ctx)),
            run_slot!("gemini", "Gemini CLI", "cli", gemini::fetch(ctx)),
            run_slot!("kimi-code", "Kimi Code", "codingPlan", coding_plans::fetch_kimi_code(ctx, None)),
            run_slot!("aliyun-coding", "阿里云 Coding Plan", "codingPlan", coding_plans::fetch_aliyun_coding(ctx, ali_key.as_deref())),
            run_slot!("volcengine-coding", "火山方舟 Coding Plan", "codingPlan", coding_plans::fetch_volcengine_coding(ctx, None)),
            run_slot!("vercel-web", "Vercel", "web", web_agents::fetch_vercel_web(ctx, cfg.vercel_token.as_deref())),
            run_slot!("glm-coding", "智谱 GLM Coding", "codingPlan", async {
                match &glm_cred {
                    Some((k, b)) => coding_plans::fetch_glm(ctx, k, b.as_deref()).await,
                    None => Err(FetchError::NotConfigured("在设置 → Coding Plan 中添加智谱 API Key 即可同步 5h / 周额度".into())),
                }
            }),
            run_slot!("minimax-coding", "MiniMax Coding", "codingPlan", async {
                match &mm_cred {
                    Some((k, b)) => coding_plans::fetch_minimax(ctx, k, b.as_deref()).await,
                    None => Err(FetchError::NotConfigured("在设置 → Coding Plan 中添加 MiniMax API Key 即可同步套餐余量".into())),
                }
            }),
            run_slot!("deepseek", "DeepSeek", "balance", async {
                match &ds_cred {
                    Some((k, _)) => balances::fetch_deepseek(ctx, k).await,
                    None => Err(FetchError::NotConfigured("在设置 → API 余额中添加 DeepSeek API Key 即可实时查看余额".into())),
                }
            }),
            run_slot!("siliconflow", "硅基流动", "balance", async {
                match &sf_cred {
                    Some((k, b)) => balances::fetch_siliconflow(ctx, k, b.as_deref()).await,
                    None => Err(FetchError::NotConfigured("在设置 → API 余额中添加硅基流动 API Key 即可实时查看余额".into())),
                }
            }),
            run_slot!("openrouter", "OpenRouter", "balance", async {
                match &or_cred {
                    Some((k, _)) => balances::fetch_openrouter(ctx, k).await,
                    None => Err(FetchError::NotConfigured("在设置 → API 余额中添加 OpenRouter API Key 即可查看剩余 Credits".into())),
                }
            }),
        );
        [
            p_ag, p_chatgpt, p_claude_web, p_grok, p_muse, p_claude, p_codex, p_trae, p_qoder,
            p_zcode, p_cb, p_cursor, p_windsurf, p_copilot, p_gemini, p_kimi, p_aliyun, p_volc,
            p_vercel, p_glm, p_mm, p_ds, p_sf, p_or,
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
    };

    let custom_fut = futures::future::join_all(
        cfg.accounts
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                let id = format!("account:{i}");
                !cfg.disabled.iter().any(|d| d == &id)
            })
            .map(|(i, acc)| {
                let id = format!("account:{i}");
                let name = acc
                    .name
                    .clone()
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| balances::default_name(&acc.kind));
                let cat = balances::category_for(&acc.kind);
                let cooled = cache.check_cooldown(&id, force_manual, now);
                async move {
                    if let Some(c) = cooled {
                        return (c, None, true);
                    }
                    let (s, rl) = guarded(&id, &name, cat, balances::fetch(ctx, acc)).await;
                    (s, rl, false)
                }
            }),
    );

    let discover_fut = async {
        if cfg.auto_discover {
            gateways::fetch_discovered_cc_switch(ctx, cache, force_manual, now)
                .await
                .into_iter()
                .filter(|(s, _, _)| !cfg.disabled.iter().any(|d| d == &s.id))
                .collect::<Vec<_>>()
        } else {
            vec![]
        }
    };

    let (builtin_res, custom_res, discovered_res) =
        tokio::join!(builtin_fut, custom_fut, discover_fut);

    let mut final_snaps = Vec::with_capacity(
        builtin_res.len() + custom_res.len() + discovered_res.len(),
    );
    let settled_at = now_ms();
    for (snap, rl, already_cooled) in builtin_res
        .into_iter()
        .chain(custom_res)
        .chain(discovered_res)
    {
        if already_cooled {
            final_snaps.push(snap);
        } else {
            final_snaps.push(cache.reconcile(snap, rl, settled_at));
        }
    }

    cache.persist_to_disk();
    final_snaps
}

/// Tier-1 Ultra-Fast Local Refresh (`< 2 ms`, zero network sockets, zero child processes).
/// Overlays live zero-network local IDE/CLI snapshots on top of hot cached remote snapshots so
/// local file changes (`Antigravity`, `Claude statusLine`, `Codex` JSONL, `Trae`, `Qoder`, `ZCode`, `WorkBuddy`)
/// update the tray ring and UI in `< 2 ms` instead of waiting ~1,400 ms on remote WAN APIs.
pub async fn fetch_local_fast(
    ctx: &Ctx,
    cfg: &Config,
    cache: &mut StabilityCache,
    prev_snaps: &[ProviderSnapshot],
) -> Vec<ProviderSnapshot> {
    use std::collections::{HashMap, HashSet};
    let enabled_set: HashSet<&str> = cfg.enabled_apps.iter().map(String::as_str).collect();
    let enabled = |id: &str| {
        (id.starts_with("account:")
            || (cfg.auto_discover && id.starts_with("ccswitch:"))
            || enabled_set.contains(id))
            && !cfg.disabled.iter().any(|d| d == id)
    };
    let mut map: HashMap<String, ProviderSnapshot> = cache
        .initial_snapshots()
        .into_iter()
        .filter(|s| enabled(&s.id))
        .map(|s| (s.id.clone(), s))
        .collect();

    // Preserve all currently-active in-memory snapshots (including `NotConfigured` / `Error` cards
    // that `StabilityCache::healthy` intentionally omits) so 1.5s local file ticks NEVER wipe out
    // newly checked apps like `volcengine-coding` or `aliyun-coding`!
    for prev in prev_snaps {
        if enabled(&prev.id) {
            map.insert(prev.id.clone(), prev.clone());
        }
    }

    let mut apply_local = |id: &str, name: &str, cat: &str, res: Result<Fetched, FetchError>| {
        if !enabled(id) {
            return;
        }
        let snap = make_snapshot(id, name, cat, res);
        if snap.status == crate::model::ProviderStatus::Ok {
            cache.update_healthy_direct(snap.clone());
            map.insert(id.to_string(), snap);
        } else if matches!(&snap.status, crate::model::ProviderStatus::Error { message } if message.contains("已过期")) {
            cache.evict(id);
            map.insert(id.to_string(), snap);
        } else {
            map.entry(id.to_string()).or_insert(snap);
        }
    };

    if enabled("antigravity") {
        apply_local("antigravity", "Antigravity", "ide", antigravity::fetch(ctx).await);
    }
    if enabled("chatgpt-web") {
        apply_local("chatgpt-web", "ChatGPT & Dots", "web", web_agents::fetch_chatgpt_web(ctx).await);
    }
    if enabled("claude-web") {
        apply_local("claude-web", "Claude 网页版", "web", web_agents::fetch_claude_web().await);
    }
    if enabled("grok-web") {
        apply_local("grok-web", "Grok / Grok Bot", "web", web_agents::fetch_grok_web().await);
    }
    if enabled("muse-web") {
        apply_local("muse-web", "Meta Muse", "web", web_agents::fetch_muse_web().await);
    }
    if enabled("windsurf") {
        apply_local("windsurf", "Windsurf", "ide", windsurf::fetch(ctx).await);
    }
    if enabled("aliyun-coding") {
        let res = match web_agents::lookup_cached_web_provider("aliyun-coding", now_ms()) {
            web_agents::WebCacheLookup::Fresh(f) => Ok(f),
            web_agents::WebCacheLookup::Expired { age_ms, .. } => Err(FetchError::Failed(format!(
                "百炼网页登录缓存已过期（{} 天前），请重新同步或填 API Key 探测限流",
                (age_ms / 86_400_000).max(1)
            ))),
            web_agents::WebCacheLookup::Missing => Err(FetchError::NotConfigured(
                "点击「静默读取 / 打开网页 ↗」同步百炼 Coding Plan 控制台".into(),
            )),
        };
        apply_local("aliyun-coding", "阿里云 Coding Plan", "codingPlan", res);
    }
    if enabled("volcengine-coding") {
        let res = match web_agents::lookup_cached_web_provider("volcengine-coding", now_ms()) {
            web_agents::WebCacheLookup::Fresh(f) => Ok(f),
            web_agents::WebCacheLookup::Expired { age_ms, .. } => Err(FetchError::Failed(format!(
                "火山方舟网页缓存已过期（{} 天前），请重新同步或在设置填 AK:SK",
                (age_ms / 86_400_000).max(1)
            ))),
            web_agents::WebCacheLookup::Missing => Err(FetchError::NotConfigured(
                "点击「静默读取 / 打开网页 ↗」同步火山方舟订阅页，或在设置中填 AK:SK".into(),
            )),
        };
        apply_local("volcengine-coding", "火山方舟 Coding Plan", "codingPlan", res);
    }
    if enabled("vercel-web") {
        let res = match web_agents::lookup_cached_web_provider("vercel-web", now_ms()) {
            web_agents::WebCacheLookup::Fresh(f) => Ok(f),
            web_agents::WebCacheLookup::Expired { age_ms, .. } => Err(FetchError::Failed(format!(
                "Vercel 网页缓存已过期（{} 天前），请重新同步或在设置填 Token",
                (age_ms / 86_400_000).max(1)
            ))),
            web_agents::WebCacheLookup::Missing => Err(FetchError::NotConfigured(
                "点击「静默读取现有登录」或「打开网页 ↗」登录 vercel.com/~/usage，也可在设置填 Vercel Token".into(),
            )),
        };
        apply_local("vercel-web", "Vercel", "web", res);
    }
    if enabled("claude")
        && let Some(f) = claude::fetch_local_only()
    {
        apply_local("claude", "Claude Code", "cli", Ok(f));
    }
    if enabled("codex")
        && let Some(f) = codex::fetch_local_only(ctx)
    {
        apply_local("codex", "Codex", "cli", Ok(f));
    }
    if enabled("trae") && cfg.trae_token.as_deref().map(str::trim).unwrap_or("").is_empty() {
        apply_local("trae", "Trae", "ide", trae::fetch(ctx, None, &cfg.trae_region).await);
    }
    if enabled("qoder") && cfg.qoder_token.as_deref().map(str::trim).unwrap_or("").is_empty() {
        apply_local("qoder", "Qoder", "ide", qoder::fetch(ctx, None, &cfg.qoder_region).await);
    }
    if enabled("codebuddy")
        && cfg
            .codebuddy_token
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
    {
        apply_local(
            "codebuddy",
            "WorkBuddy",
            "ide",
            zcode_buddy::fetch_codebuddy(ctx, None).await,
        );
    }

    let canonical_order = [
        "antigravity",
        "chatgpt-web",
        "claude-web",
        "grok-web",
        "muse-web",
        "claude",
        "codex",
        "trae",
        "qoder",
        "zcode",
        "codebuddy",
        "cursor",
        "windsurf",
        "copilot",
        "gemini",
        "kimi-code",
        "aliyun-coding",
        "volcengine-coding",
        "vercel-web",
        "glm-coding",
        "minimax-coding",
        "deepseek",
        "siliconflow",
        "openrouter",
    ];
    let mut ordered = Vec::with_capacity(map.len());
    for id in canonical_order {
        if let Some(s) = map.remove(id) {
            ordered.push(s);
        }
    }
    let mut rest: Vec<_> = map.into_values().collect();
    rest.sort_by(|a, b| a.id.cmp(&b.id));
    ordered.extend(rest);
    ordered
}

/// Detects HTTP-200 business-envelope auth/quota failures used by several domestic APIs
/// (MiniMax `base_resp.status_code != 0`, GLM/Trae/Qoder `success == false` or `code not in {0, 200}`).
pub fn check_envelope_error(body: &Value, what: &str) -> Result<(), FetchError> {
    if let Some(code) = body.pointer("/base_resp/status_code").and_then(as_i64)
        && code != 0
    {
        let msg = body
            .pointer("/base_resp/status_msg")
            .and_then(Value::as_str)
            .unwrap_or("上游返回业务错误");
        return Err(FetchError::Failed(redact_secrets(&format!(
            "{what} 错误 ({code}): {msg}"
        ))));
    }
    if body.get("success").and_then(Value::as_bool) == Some(false) {
        let msg = body
            .get("msg")
            .or_else(|| body.get("message"))
            .or_else(|| body.get("error"))
            .and_then(Value::as_str)
            .unwrap_or("请求未成功");
        return Err(FetchError::Failed(redact_secrets(&format!("{what}: {msg}"))));
    }
    if let Some(code) = body.get("code").and_then(as_i64)
        && code != 0
        && code != 200
    {
        let msg = body
            .get("msg")
            .or_else(|| body.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("接口返回非成功状态码");
        return Err(FetchError::Failed(redact_secrets(&format!(
            "{what} 错误 ({code}): {msg}"
        ))));
    }
    Ok(())
}

/// Turns a non-2xx HTTP response into a structured `FetchError`, extracting `Retry-After` on 429.
pub async fn check_status(
    resp: reqwest::Response,
    what: &str,
) -> Result<reqwest::Response, FetchError> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let retry_after = resp
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok());
    let body = resp.text().await.unwrap_or_default();
    let short_body: String = redact_secrets(&body).chars().take(160).collect();

    if status.as_u16() == 429 {
        let wait = retry_after.unwrap_or(120);
        return Err(FetchError::RateLimited {
            retry_after_secs: wait,
            message: format!("{what} 请求过频 (HTTP 429)，已自动退避 {wait}s"),
        });
    }

    let hint = match status.as_u16() {
        401 | 403 => "（登录凭证已过期或无权限）",
        500..=599 => "（上游服务暂时异常）",
        _ => "",
    };
    Err(FetchError::Failed(format!(
        "{what} HTTP {status}{hint}: {short_body}"
    )))
}

pub fn read_json(path: &std::path::Path) -> Result<Value, FetchError> {
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(text.trim_start_matches('\u{feff}'))?)
}

pub fn as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64().filter(|f| f.is_finite()),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|f| f.is_finite()),
        _ => None,
    }
}

pub fn as_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

pub fn jwt_claims(token: &str) -> Option<Value> {
    use base64::Engine;
    let payload = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_payload_decodes_and_nan_strings_rejected() {
        let t = "e30.eyJzdWIiOiJhdXRoMHx1c2VyXzEifQ.sig";
        assert_eq!(jwt_claims(t).unwrap()["sub"], "auth0|user_1");
        assert!(as_f64(&Value::String("NaN".into())).is_none());
        assert!(as_f64(&Value::String("inf".into())).is_none());
        assert_eq!(as_f64(&Value::String("42.5".into())), Some(42.5));
    }

    #[test]
    fn envelope_errors_caught_and_redacted() {
        let mm = serde_json::json!({"base_resp": {"status_code": 1004, "status_msg": "invalid key sk-abc123456789"}});
        let err = check_envelope_error(&mm, "MiniMax").unwrap_err();
        match err {
            FetchError::Failed(m) => {
                assert!(m.contains("1004"));
                assert!(!m.contains("abc123456789"));
            }
            _ => panic!("expected Failed"),
        }

        let glm = serde_json::json!({"code": 401, "success": false, "msg": "token expired"});
        assert!(check_envelope_error(&glm, "GLM").is_err());

        let ok_glm = serde_json::json!({"code": 200, "success": true, "data": {}});
        assert!(check_envelope_error(&ok_glm, "GLM").is_ok());
    }
}
