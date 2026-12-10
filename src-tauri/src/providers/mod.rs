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
    let enabled = |id: &str| !cfg.disabled.iter().any(|d| d == id);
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

    let builtin_fut = async {
        let (p_ag, p_claude, p_codex, p_trae, p_qoder, p_zcode, p_cb, p_cursor, p_copilot, p_gemini, p_kimi) = tokio::join!(
            run_slot!("antigravity", "Antigravity", "ide", antigravity::fetch(ctx)),
            run_slot!("claude", "Claude Code", "cli", claude::fetch(ctx)),
            run_slot!("codex", "Codex", "cli", codex::fetch(ctx)),
            run_slot!("trae", "Trae", "ide", trae::fetch(ctx, trae_tok, trae_reg)),
            run_slot!("qoder", "Qoder", "ide", qoder::fetch(ctx, qoder_tok, qoder_reg)),
            run_slot!("zcode", "ZCode", "ide", zcode_buddy::fetch_zcode(ctx)),
            run_slot!("codebuddy", "WorkBuddy", "ide", zcode_buddy::fetch_codebuddy(ctx, cb_tok)),
            run_slot!("cursor", "Cursor", "ide", cursor::fetch(ctx, cursor_tok)),
            run_slot!("copilot", "GitHub Copilot", "ide", copilot::fetch(ctx)),
            run_slot!("gemini", "Gemini CLI", "cli", gemini::fetch(ctx)),
            run_slot!("kimi-code", "Kimi Code", "codingPlan", coding_plans::fetch_kimi_code(ctx, None)),
        );
        [
            p_ag, p_claude, p_codex, p_trae, p_qoder, p_zcode, p_cb, p_cursor, p_copilot, p_gemini, p_kimi,
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
    };

    let custom_fut = futures::future::join_all(cfg.accounts.iter().enumerate().map(|(i, acc)| {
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
    }));

    let discover_fut = async {
        if cfg.auto_discover {
            gateways::fetch_discovered_cc_switch(ctx)
                .await
                .into_iter()
                .map(|(s, rl)| (s, rl, false))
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
}
