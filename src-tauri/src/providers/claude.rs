//! Claude Code quota extractor:
//! 1. Zero-API `statusLine` telemetry cache (`~/.quotatray/claude-statusline.json`).
//! 2. Official subscription OAuth (`~/.claude/.credentials.json` -> `/api/oauth/usage`).
//! 3. Automatic upstream penetration when `~/.claude/settings.json` configures `ANTHROPIC_BASE_URL`
//!    (e.g. Zhipu GLM Coding Plan, MiniMax, Kimi Code, New-API relay, or local FreeLLMAPI gateway).

use super::{as_f64, as_i64, check_status, gateways, read_json, Ctx};
use crate::config::{atomic_write, claude_statusline_cache_path};
use crate::model::{
    epoch_to_ms, fmt_money, now_ms, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow,
};
use serde_json::{json, Value};
use std::io::Read;
use std::path::PathBuf;

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const STATUSLINE_MAX_AGE_MS: i64 = 6 * 3600 * 1000;

fn claude_dir(ctx: &Ctx) -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| ctx.home.join(".claude"))
}

/// CLI entry point for `quotatray statusline`: reads Claude Code's statusLine JSON from stdin,
/// persists `rate_limits` atomically, and prints a compact status badge back to Claude's footer.
pub fn ingest_statusline_stdin() -> i32 {
    let mut raw = String::new();
    if std::io::stdin()
        .take(256 * 1024)
        .read_to_string(&mut raw)
        .is_err()
    {
        return 0;
    }
    let Ok(v) = serde_json::from_str::<Value>(raw.trim().trim_start_matches('\u{feff}')) else {
        return 0;
    };
    if v.get("rate_limits").is_some_and(Value::is_object) {
        let wrapped = json!({
            "savedAtMs": now_ms(),
            "payload": v
        });
        let path = claude_statusline_cache_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = atomic_write(&path, &wrapped.to_string());
        if let Some(pct) = v.pointer("/rate_limits/five_hour/used_percentage").and_then(as_f64) {
            print!("5h {:.0}%", pct.clamp(0.0, 100.0));
        }
    }
    0
}

/// Zero-network local statusLine reader (<1ms) used by both `fetch` and `fetch_local_fast`.
pub fn fetch_local_only() -> Option<Fetched> {
    let sl_path = claude_statusline_cache_path();
    if sl_path.exists()
        && let Ok(cached) = read_json(&sl_path)
        && let Some(saved_at) = cached["savedAtMs"].as_i64()
        && now_ms() - saved_at <= STATUSLINE_MAX_AGE_MS
    {
        let wins = parse_statusline(&cached["payload"], now_ms());
        if !wins.is_empty() {
            let model = cached
                .pointer("/payload/model/display_name")
                .and_then(Value::as_str)
                .map(str::to_string);
            return Some(Fetched {
                plan: model.or_else(|| Some("Pro / Max".into())),
                source: "Claude Code statusLine 实时推送".into(),
                windows: wins,
            });
        }
    }
    None
}

pub async fn fetch(ctx: &Ctx) -> Result<Fetched, FetchError> {
    // 1. Fresh zero-network statusLine snapshot
    if let Some(f) = fetch_local_only() {
        return Ok(f);
    }

    let dir = claude_dir(ctx);
    let mut cred_source = "Claude OAuth /api/oauth/usage".to_string();
    let cred_path = if dir.join(".credentials.json").exists() {
        dir.join(".credentials.json")
    } else if let Some((distro, wsl_p)) = crate::wsl::find_first_file_in_wsl(".claude/.credentials.json") {
        cred_source = format!("Claude OAuth (WSL2 {distro})");
        wsl_p
    } else {
        dir.join(".credentials.json")
    };

    // 2. Official OAuth credentials (Windows host or WSL2!)
    if cred_path.exists() {
        let creds = read_json(&cred_path)?;
        let oauth = &creds["claudeAiOauth"];
        if let Some(token) = oauth["accessToken"].as_str() {
            if let Some(exp) = oauth["expiresAt"].as_i64()
                && exp < now_ms()
            {
                return Err(FetchError::Failed(
                    "Claude OAuth 令牌已过期，终端运行一次 claude 即可自动刷新".into(),
                ));
            }
            let plan = oauth["subscriptionType"].as_str().map(plan_label);
            let resp = ctx
                .http
                .get(USAGE_URL)
                .bearer_auth(token)
                .header("anthropic-beta", "oauth-2025-04-20")
                .header("Accept", "application/json")
                .send()
                .await?;
            let body: Value = check_status(resp, "Claude 用量接口").await?.json().await?;
            return Ok(Fetched {
                plan,
                source: cred_source,
                windows: parse_usage(&body),
            });
        }
    }

    // 3. Automatic upstream penetration from `~/.claude/settings.json` (Windows host or WSL2)
    let settings_file = if dir.join("settings.json").exists() {
        dir.join("settings.json")
    } else if let Some((_, wsl_s)) = crate::wsl::find_first_file_in_wsl(".claude/settings.json") {
        wsl_s
    } else {
        dir.join("settings.json")
    };
    if let Some((base_url, api_key, model)) = read_custom_upstream(&settings_file) {
        let mut fetched =
            gateways::probe_upstream(ctx, &base_url, api_key.as_deref(), model.as_deref()).await?;
        if fetched.plan.is_none() {
            fetched.plan = Some("代理接入".into());
        }
        return Ok(fetched);
    }

    Err(FetchError::NotConfigured(
        "未检测到 Claude 订阅或自定义网关配置".into(),
    ))
}

fn read_custom_upstream(settings_path: &std::path::Path) -> Option<(String, Option<String>, Option<String>)> {
    let v = read_json(settings_path).ok()?;
    let env = v.get("env")?;
    let base = env["ANTHROPIC_BASE_URL"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let key = env["ANTHROPIC_AUTH_TOKEN"]
        .as_str()
        .or_else(|| env["ANTHROPIC_API_KEY"].as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let model = env["ANTHROPIC_MODEL"]
        .as_str()
        .or_else(|| env["ANTHROPIC_DEFAULT_SONNET_MODEL"].as_str())
        .map(str::to_string);
    Some((base, key, model))
}

fn plan_label(s: &str) -> String {
    match s {
        "pro" => "Pro".into(),
        "max" => "Max".into(),
        "team" => "Team".into(),
        "enterprise" => "Enterprise".into(),
        other => other.to_string(),
    }
}

pub fn parse_statusline(payload: &Value, now: i64) -> Vec<QuotaWindow> {
    let rl = &payload["rate_limits"];
    let mut out = vec![];
    for (key, label, secs) in [
        ("five_hour", "5 小时窗口", 5 * 3600),
        ("seven_day", "每周总限额", 7 * 86400),
    ] {
        let b = &rl[key];
        let Some(pct) = b.get("used_percentage").and_then(as_f64) else { continue };
        let resets = b.get("resets_at").and_then(as_i64).map(epoch_to_ms);
        let effective_pct = if resets.is_some_and(|r| r <= now) {
            0.0
        } else {
            pct
        };
        out.push(
            QuotaWindow::percent(key, label, effective_pct)
                .resets(resets.filter(|&r| r > now))
                .window(Some(secs)),
        );
    }
    out
}

pub fn parse_usage(body: &Value) -> Vec<QuotaWindow> {
    let mut out = vec![];
    let Some(map) = body.as_object() else { return out };

    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort_by_key(|k| match k.as_str() {
        "five_hour" => (0, String::new()),
        "seven_day" => (1, String::new()),
        other => (2, other.to_string()),
    });

    for key in keys {
        let v = &map[key];
        let Some(util) = v.get("utilization").and_then(as_f64) else { continue };
        if key == "extra_usage" {
            continue;
        }
        let (label, window) = match key.as_str() {
            "five_hour" => ("5 小时窗口".to_string(), Some(5 * 3600)),
            "seven_day" => ("每周（全部模型）".to_string(), Some(7 * 86400)),
            k if k.starts_with("seven_day_") => (
                format!("每周 {}", title(&k["seven_day_".len()..])),
                Some(7 * 86400),
            ),
            k => (k.replace('_', " "), None),
        };
        let resets = v
            .get("resets_at")
            .and_then(|r| r.as_str())
            .and_then(parse_rfc3339_ms);
        out.push(QuotaWindow::percent(key, &label, util).resets(resets).window(window));
    }

    let extra = &body["extra_usage"];
    if extra["is_enabled"].as_bool() == Some(true) {
        let used = extra["used_credits"].as_f64().map(|c| c / 100.0);
        let limit = extra["monthly_limit"].as_f64().map(|c| c / 100.0);
        let pct = extra["utilization"].as_f64().or(match (used, limit) {
            (Some(u), Some(l)) if l > 0.0 => Some(u / l * 100.0),
            _ => None,
        });
        let detail = match (used, limit) {
            (Some(u), Some(l)) => Some(format!("{} / {}", fmt_money("$", u), fmt_money("$", l))),
            (Some(u), None) => Some(fmt_money("$", u)),
            _ => None,
        };
        let mut w = QuotaWindow::percent("extra_usage", "额外按量额度", pct.unwrap_or(0.0))
            .with_detail(detail);
        if pct.is_none() {
            w.used_percent = None;
        }
        out.push(w);
    }
    out
}

fn title(s: &str) -> String {
    s.split('_')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typical_oauth_response() {
        let body = json!({
            "five_hour": {"utilization": 42.0, "resets_at": "2026-12-10T05:00:00Z"},
            "seven_day": {"utilization": 13, "resets_at": "2026-12-15T00:00:00+00:00"},
            "seven_day_opus": null,
            "seven_day_sonnet": {"utilization": 7.5, "resets_at": null},
            "extra_usage": {"is_enabled": true, "monthly_limit": 5000, "used_credits": 1234, "utilization": 24.68}
        });
        let w = parse_usage(&body);
        assert_eq!(w.len(), 4);
        assert_eq!(w[0].used_percent, Some(42.0));
        assert_eq!(w[3].detail.as_deref(), Some("$12.34 / $50.00"));
    }

    #[test]
    fn parses_statusline_payload() {
        let p = json!({
            "rate_limits": {
                "five_hour": {"used_percentage": 34.5, "resets_at": 1_900_000_000},
                "seven_day": {"used_percentage": 12.0, "resets_at": 1_900_500_000}
            }
        });
        let w = parse_statusline(&p, 1_800_000_000_000);
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].used_percent, Some(34.5));
        assert_eq!(w[0].resets_at, Some(1_900_000_000_000));
    }
}
