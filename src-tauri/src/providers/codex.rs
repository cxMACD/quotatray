//! OpenAI Codex (ChatGPT plan & custom gateway) quota extractor.
//!
//! 1. Official ChatGPT login (`~/.codex/auth.json` -> `/backend-api/wham/usage`), with memory-only
//!    OAuth `refresh_token` renewal when `access_token` expires.
//! 2. $O(1)$ 64 KB tail scan of `~/.codex/sessions/**/*.jsonl` for `rate_limits` events (Invariant I4).
//! 3. Automatic upstream gateway probe from `~/.codex/config.toml` (e.g. local `magpie`).

use super::{as_f64, as_i64, check_status, gateways, read_json, Ctx};
use crate::model::{epoch_to_ms, now_ms, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const REFRESH_URL: &str = "https://auth.openai.com/oauth/token";
const CODEX_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const TAIL_BYTES: u64 = 64 * 1024;

fn codex_home(ctx: &Ctx) -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| ctx.home.join(".codex"))
}

/// Zero-network $O(1)$ 64 KB session tail reader (<1ms) used by `fetch_local_fast`.
pub fn fetch_local_only(ctx: &Ctx) -> Option<Fetched> {
    let home = codex_home(ctx);
    latest_rate_limits_from_logs(&home.join("sessions")).ok().flatten()
}

pub async fn fetch(ctx: &Ctx) -> Result<Fetched, FetchError> {
    let host_home = codex_home(ctx);
    let (home, wsl_tag) = if host_home.exists() {
        (host_home, None)
    } else if let Some((distro, wsl_dir)) = crate::wsl::find_first_dir_in_wsl(".codex") {
        (wsl_dir, Some(distro))
    } else {
        return Err(FetchError::NotConfigured("未检测到 Codex CLI（宿主机或 WSL2）".into()));
    };

    let tag_source = |mut f: Fetched| {
        if let Some(ref d) = wsl_tag {
            f.source = format!("{} (WSL2 {d})", f.source);
        }
        f
    };

    let api_err = match read_auth(&home) {
        Some(auth) => match fetch_with_refresh(ctx, &auth).await {
            Ok(f) => return Ok(tag_source(f)),
            Err(e) => Some(e),
        },
        None => None,
    };

    if let Some(f) = latest_rate_limits_from_logs(&home.join("sessions"))? {
        return Ok(tag_source(f));
    }

    if let Some((base_url, model)) = read_custom_gateway(&home.join("config.toml"))
        && let Ok(mut f) = gateways::probe_upstream(ctx, &base_url, None, model.as_deref()).await
    {
        if f.plan.is_none() {
            f.plan = Some("代理接入".into());
        }
        return Ok(f);
    }

    Err(api_err.unwrap_or_else(|| {
        FetchError::NotConfigured("Codex 未登录 ChatGPT 套餐账号".into())
    }))
}

struct CodexAuth {
    access_token: String,
    refresh_token: Option<String>,
    account_id: Option<String>,
}

fn read_auth(home: &Path) -> Option<CodexAuth> {
    let auth = read_json(&home.join("auth.json")).ok()?;
    let tokens = &auth["tokens"];
    let access_token = tokens["access_token"].as_str()?.trim().to_string();
    if access_token.is_empty() {
        return None;
    }
    Some(CodexAuth {
        access_token,
        refresh_token: tokens["refresh_token"].as_str().map(str::to_string),
        account_id: tokens["account_id"].as_str().map(str::to_string),
    })
}

async fn fetch_with_refresh(ctx: &Ctx, auth: &CodexAuth) -> Result<Fetched, FetchError> {
    let first = send_usage_req(ctx, &auth.access_token, auth.account_id.as_deref()).await?;
    if first.status().as_u16() == 401
        && let Some(rt) = auth.refresh_token.as_deref()
        && let Ok(new_tok) = refresh_access_token(ctx, rt).await
    {
        let retry = send_usage_req(ctx, &new_tok, auth.account_id.as_deref()).await?;
        let body: Value = check_status(retry, "ChatGPT 用量接口").await?.json().await?;
        return Ok(parse_api(&body));
    }
    let body: Value = check_status(first, "ChatGPT 用量接口").await?.json().await?;
    Ok(parse_api(&body))
}

async fn send_usage_req(
    ctx: &Ctx,
    token: &str,
    account: Option<&str>,
) -> Result<reqwest::Response, FetchError> {
    let mut req = ctx
        .http
        .get(USAGE_URL)
        .bearer_auth(token)
        .header("Accept", "application/json");
    if let Some(a) = account {
        req = req.header("ChatGPT-Account-Id", a);
    }
    Ok(req.send().await?)
}

async fn refresh_access_token(ctx: &Ctx, refresh_token: &str) -> Result<String, FetchError> {
    let resp = ctx
        .http
        .post(REFRESH_URL)
        .json(&json!({
            "client_id": CODEX_CLIENT_ID,
            "grant_type": "refresh_token",
            "refresh_token": refresh_token,
        }))
        .send()
        .await?;
    let body: Value = check_status(resp, "Codex 令牌续期").await?.json().await?;
    body["access_token"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| FetchError::Failed("Codex 令牌续期未返回 access_token".into()))
}

fn read_custom_gateway(config_toml: &Path) -> Option<(String, Option<String>)> {
    let text = std::fs::read_to_string(config_toml).ok()?;
    let doc: toml_edit::DocumentMut = text.parse().ok()?;
    let model = doc.get("model").and_then(|v| v.as_str()).map(str::to_string);
    let active_provider = doc.get("model_provider").and_then(|v| v.as_str());

    let providers = doc.get("model_providers")?.as_table()?;
    if let Some(p) = active_provider
        && let Some(base) = providers.get(p).and_then(|t| t.get("base_url")).and_then(|v| v.as_str())
    {
        return Some((base.to_string(), model));
    }
    for (_, item) in providers.iter() {
        if let Some(base) = item.get("base_url").and_then(|v| v.as_str()) {
            return Some((base.to_string(), model));
        }
    }
    None
}

pub fn parse_api(body: &Value) -> Fetched {
    let rl = &body["rate_limit"];
    let mut windows = vec![];
    for (key, id) in [("primary_window", "primary"), ("secondary_window", "secondary")] {
        let w = &rl[key];
        let Some(used) = w.get("used_percent").and_then(as_f64) else { continue };
        let secs = w.get("limit_window_seconds").and_then(as_i64);
        let resets = w
            .get("reset_at")
            .and_then(as_i64)
            .map(epoch_to_ms)
            .or_else(|| {
                w.get("reset_after_seconds")
                    .and_then(as_i64)
                    .map(|s| now_ms() + s * 1000)
            });
        windows.push(
            QuotaWindow::percent(id, &window_label(id, secs), used)
                .resets(resets)
                .window(secs),
        );
    }
    let credits = &body["credits"];
    if credits["has_credits"].as_bool() == Some(true) {
        let detail = if credits["unlimited"].as_bool() == Some(true) {
            "无限".to_string()
        } else {
            credits
                .get("balance")
                .and_then(as_f64)
                .map(|b| format!("${b:.2}"))
                .unwrap_or_default()
        };
        windows.push(QuotaWindow::balance("credits", "额外 Credits", detail));
    }
    Fetched {
        plan: body["plan_type"].as_str().map(capitalize),
        source: "ChatGPT /backend-api/wham/usage".into(),
        windows,
    }
}

fn window_label(id: &str, secs: Option<i64>) -> String {
    match secs {
        Some(s) if s > 0 && s <= 6 * 3600 => {
            format!("{} 小时窗口", (s as f64 / 3600.0).round() as i64)
        }
        Some(s) if (6 * 86400..=8 * 86400).contains(&s) => "每周限额".into(),
        Some(s) if s >= 86400 => format!("{} 天窗口", s / 86400),
        _ if id == "primary" => "短期窗口".into(),
        _ => "长期窗口".into(),
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// $O(1)$ tail scan: reads at most the last 64 KB of the newest session JSONL files.
pub fn tail_read_latest_rate_limits(path: &Path, now: i64) -> Result<Option<Fetched>, FetchError> {
    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let offset = len.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(offset))?;
    let mut buf = Vec::with_capacity((len - offset) as usize);
    file.read_to_end(&mut buf)?;
    let text = String::from_utf8_lossy(&buf);
    // If we seeked mid-file, skip the first potentially partial line.
    let slice = if offset > 0 {
        text.find('\n').map(|i| &text[i + 1..]).unwrap_or("")
    } else {
        &text
    };

    for line in slice.lines().rev() {
        if !line.contains("\"rate_limits\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if let Some(found) = parse_log_event(&v, now) {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

pub fn newest_session_file(sessions: &Path) -> Option<PathBuf> {
    if !sessions.exists() {
        return None;
    }
    let mut files = vec![];
    let _ = collect_newest_jsonl(sessions, &mut files, 1);
    files.into_iter().next()
}

fn latest_rate_limits_from_logs(sessions: &Path) -> Result<Option<Fetched>, FetchError> {
    if !sessions.exists() {
        return Ok(None);
    }
    let mut files = vec![];
    collect_newest_jsonl(sessions, &mut files, 20)?;
    let now = now_ms();
    for f in files {
        if let Some(found) = tail_read_latest_rate_limits(&f, now)? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

fn collect_newest_jsonl(dir: &Path, out: &mut Vec<PathBuf>, limit: usize) -> Result<(), FetchError> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| std::cmp::Reverse(e.file_name()));
    for e in entries {
        if out.len() >= limit {
            break;
        }
        let path = e.path();
        if path.is_dir() {
            collect_newest_jsonl(&path, out, limit)?;
        } else if path.extension().is_some_and(|x| x == "jsonl") {
            out.push(path);
        }
    }
    Ok(())
}

pub fn parse_log_event(v: &Value, now: i64) -> Option<Fetched> {
    let rl = v
        .pointer("/payload/rate_limits")
        .or_else(|| v.get("rate_limits"))
        .filter(|r| r.is_object())?;
    let event_ms = v["timestamp"]
        .as_str()
        .and_then(parse_rfc3339_ms)
        .unwrap_or(now);
    let mut windows = vec![];
    for id in ["primary", "secondary"] {
        let w = &rl[id];
        let Some(used) = w.get("used_percent").and_then(as_f64) else { continue };
        let secs = w.get("window_minutes").and_then(as_i64).map(|m| m * 60);
        let resets = w
            .get("resets_at")
            .and_then(as_i64)
            .map(epoch_to_ms)
            .or_else(|| {
                w.get("resets_in_seconds")
                    .and_then(as_i64)
                    .map(|s| event_ms + s * 1000)
            });
        let mut win = QuotaWindow::percent(id, &window_label(id, secs), used)
            .resets(resets)
            .window(secs);
        if let Some(r) = resets
            && r <= now
        {
            win.used_percent = Some(0.0);
            win.resets_at = None;
            win.detail = Some("已重置".into());
        }
        windows.push(win);
    }
    if windows.is_empty() {
        return None;
    }
    let age_min = (now - event_ms).max(0) / 60_000;
    Some(Fetched {
        plan: rl["plan_type"].as_str().map(capitalize),
        source: format!("本地会话快照（{age_min} 分钟前）"),
        windows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_scan_matches_large_file_latest_event() {
        let dir = std::env::temp_dir().join(format!("qt-codex-tail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.jsonl");
        let mut content = String::new();
        // 100 KB of padding lines before the real rate_limits line
        for i in 0..1200 {
            content.push_str(&format!("{{\"seq\":{i},\"pad\":\"{}\"}}\n", "x".repeat(80)));
        }
        let ev = json!({
            "timestamp": "2026-12-10T05:00:00Z",
            "payload": {"rate_limits": {"primary": {"used_percent": 37.5, "window_minutes": 300, "resets_in_seconds": 3600}}}
        });
        content.push_str(&ev.to_string());
        content.push('\n');
        std::fs::write(&path, content).unwrap();

        let now = parse_rfc3339_ms("2026-12-10T05:01:00Z").unwrap();
        let res = tail_read_latest_rate_limits(&path, now).unwrap().unwrap();
        assert_eq!(res.windows[0].used_percent, Some(37.5));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
