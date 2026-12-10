//! GitHub Copilot premium request quota.
//!
//! Token sources, in order: Copilot editor plugins (`github-copilot/apps.json|hosts.json`),
//! then `gh auth token`.

use super::{as_f64, check_status, read_json, Ctx};
use crate::model::{parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use serde_json::Value;
use std::path::PathBuf;

const USER_URL: &str = "https://api.github.com/copilot_internal/user";

fn copilot_dirs(ctx: &Ctx) -> Vec<PathBuf> {
    let mut v = vec![];
    if let Some(local) = dirs::data_local_dir() {
        v.push(local.join("github-copilot"));
    }
    v.push(ctx.home.join(".config").join("github-copilot"));
    v
}

fn token_from_plugin_files(ctx: &Ctx) -> Option<String> {
    for dir in copilot_dirs(ctx) {
        for file in ["apps.json", "hosts.json"] {
            let Ok(v) = read_json(&dir.join(file)) else { continue };
            let Some(map) = v.as_object() else { continue };
            for (host, entry) in map {
                if host.starts_with("github.com")
                    && let Some(t) = entry["oauth_token"].as_str() {
                        return Some(t.to_string());
                    }
            }
        }
    }
    None
}

fn token_from_gh() -> Option<String> {
    let mut cmd = std::process::Command::new("gh");
    cmd.args(["auth", "token"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let t = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!t.is_empty()).then_some(t)
}

pub async fn fetch(ctx: &Ctx) -> Result<Fetched, FetchError> {
    let (token, source) = match token_from_plugin_files(ctx) {
        Some(t) => (t, "Copilot 插件登录"),
        None => match tokio::task::spawn_blocking(token_from_gh).await.ok().flatten() {
            Some(t) => (t, "gh CLI 登录"),
            None => {
                return Err(FetchError::NotConfigured(
                    "未找到 GitHub 登录：在 VS Code 登录 Copilot，或运行 gh auth login".into(),
                ))
            }
        },
    };
    let resp = ctx
        .http
        .get(USER_URL)
        .header("Authorization", format!("token {token}"))
        .header("Accept", "application/json")
        .header("Editor-Version", "vscode/1.100.0")
        .header("X-GitHub-Api-Version", "2025-04-01")
        .send()
        .await?;
    let body: Value = check_status(resp, "Copilot 用户接口").await?.json().await?;
    let mut f = parse_user(&body);
    f.source = format!("api.github.com copilot_internal（{source}）");
    Ok(f)
}

pub fn parse_user(body: &Value) -> Fetched {
    let resets = body["quota_reset_date_utc"]
        .as_str()
        .and_then(parse_rfc3339_ms)
        .or_else(|| {
            body["quota_reset_date"]
                .as_str()
                .and_then(|d| parse_rfc3339_ms(&format!("{d}T00:00:00Z")))
        });
    let mut windows = vec![];
    if let Some(snaps) = body["quota_snapshots"].as_object() {
        let order = ["premium_interactions", "chat", "completions"];
        let mut keys: Vec<&String> = snaps.keys().collect();
        keys.sort_by_key(|k| order.iter().position(|o| o == k).unwrap_or(order.len()));
        for key in keys {
            let s = &snaps[key];
            let label = match key.as_str() {
                "premium_interactions" => "Premium 请求",
                "chat" => "Chat",
                "completions" => "代码补全",
                other => other,
            };
            if s["unlimited"].as_bool() == Some(true) {
                windows.push(QuotaWindow::balance(key, label, "无限"));
                continue;
            }
            let Some(pct_left) = s.get("percent_remaining").and_then(as_f64) else { continue };
            let detail = match (s.get("remaining").and_then(as_f64), s.get("entitlement").and_then(as_f64)) {
                (Some(r), Some(e)) => Some(format!("剩余 {r:.0} / {e:.0}")),
                _ => None,
            };
            windows.push(
                QuotaWindow::percent(key, label, 100.0 - pct_left)
                    .resets(resets)
                    .window(Some(30 * 86400))
                    .with_detail(detail),
            );
        }
    }
    Fetched {
        plan: body["copilot_plan"].as_str().map(str::to_string),
        source: String::new(),
        windows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_quota_snapshots() {
        let body = json!({
            "copilot_plan": "individual",
            "quota_reset_date": "2027-01-01",
            "quota_snapshots": {
                "chat": {"unlimited": true},
                "premium_interactions": {"entitlement": 300, "remaining": 120, "percent_remaining": 40.0, "unlimited": false}
            }
        });
        let f = parse_user(&body);
        assert_eq!(f.plan.as_deref(), Some("individual"));
        assert_eq!(f.windows[0].id, "premium_interactions");
        assert_eq!(f.windows[0].used_percent, Some(60.0));
        assert_eq!(f.windows[0].detail.as_deref(), Some("剩余 120 / 300"));
        assert!(f.windows[0].resets_at.is_some());
        assert_eq!(f.windows[1].detail.as_deref(), Some("无限"));
    }
}
