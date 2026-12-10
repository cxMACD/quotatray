//! Alibaba Qoder / Qoder CN credits & quota extractor.
//!
//! 1. With a configured Qoder PAT / Session token, queries `big_model_credits` for exact Credits usage.
//! 2. Without a token, detects local `.qoder` / `.qoder-cn` login status cleanly.

use super::{as_f64, as_i64, check_envelope_error, check_status, read_json, Ctx};
use crate::model::{epoch_to_ms, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use serde_json::Value;

pub async fn fetch(ctx: &Ctx, token: Option<&str>, region: &str) -> Result<Fetched, FetchError> {
    if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
        return fetch_credits_api(ctx, tok, region).await;
    }

    for (dir, label) in [(".qoder-cn", "Qoder CN"), (".qoder", "Qoder")] {
        let status_file = ctx.home.join(dir).join(".qoder-app-status.json");
        if !status_file.exists() {
            continue;
        }
        let Ok(v) = read_json(&status_file) else { continue };
        if v["logged_in"].as_bool() == Some(true) {
            let ver = v["version"].as_str().unwrap_or("");
            let detail = if ver.is_empty() {
                "已登录 · 设置填 PAT 可查精确 Credits".to_string()
            } else {
                format!("v{ver} 已登录 · 设置填 PAT 可查 Credits")
            };
            return Ok(Fetched {
                plan: Some(label.into()),
                source: format!("{dir}/.qoder-app-status.json"),
                windows: vec![QuotaWindow::balance("status", "账号状态", detail)],
            });
        }
    }

    Err(FetchError::NotConfigured(
        "未检测到 Qoder / Qoder CN 登录，或在设置填入 Qoder PAT".into(),
    ))
}

async fn fetch_credits_api(ctx: &Ctx, token: &str, region: &str) -> Result<Fetched, FetchError> {
    let base = if region.eq_ignore_ascii_case("global") {
        "https://qoder.com"
    } else {
        "https://qoder.com.cn"
    };
    let url = format!("{base}/api/v2/me/usages/big_model_credits");
    let mut req = ctx.http.get(&url).header("Accept", "application/json");
    if token.contains('=') && token.contains(';') {
        req = req.header("Cookie", token);
    } else {
        req = req.bearer_auth(token.trim_start_matches("Bearer ").trim());
    }
    let resp = req.send().await?;
    let body: Value = check_status(resp, "Qoder Credits 接口").await?.json().await?;
    check_envelope_error(&body, "Qoder")?;
    let mut f = parse_credits(&body);
    f.source = format!("{base} big_model_credits");
    Ok(f)
}

pub fn parse_credits(body: &Value) -> Fetched {
    let root = body.get("data").unwrap_or(body);
    let mut windows = vec![];

    // Supports both flat `{used, total, remaining, expireAt}` and array `packages / resourcePackages`.
    let used = root
        .get("used")
        .or_else(|| root.get("usedCredits"))
        .or_else(|| root.get("usedValue"))
        .or_else(|| root.get("used_credits"))
        .and_then(as_f64);
    let total = root
        .get("total")
        .or_else(|| root.get("totalCredits"))
        .or_else(|| root.get("limitValue"))
        .or_else(|| root.get("total_credits"))
        .or_else(|| root.get("quota"))
        .and_then(as_f64);
    let resets = extract_time_ms(root, &["resetAt", "reset_at", "expireAt", "expiresAt", "end_time"]);

    if let (Some(u), Some(t)) = (used, total)
        && t > 0.0
    {
        let rem = (t - u).max(0.0);
        windows.push(
            QuotaWindow::percent("credits", "Big Model Credits", u / t * 100.0)
                .resets(resets)
                .window(Some(30 * 86400))
                .with_detail(Some(format!("剩余 {rem:.0} / {t:.0}"))),
        );
    }

    if let Some(pkgs) = root
        .get("resourcePackages")
        .or_else(|| root.get("packages"))
        .and_then(Value::as_array)
    {
        for (i, p) in pkgs.iter().enumerate() {
            let u = p.get("usedValue").or_else(|| p.get("used")).and_then(as_f64);
            let t = p.get("limitValue").or_else(|| p.get("total")).and_then(as_f64);
            let (Some(u), Some(t)) = (u, t) else { continue };
            if t <= 0.0 {
                continue;
            }
            let label = p["name"].as_str().unwrap_or("资源包");
            let exp = extract_time_ms(p, &["expiresAt", "expireAt", "resetAt"]);
            windows.push(
                QuotaWindow::percent(&format!("pkg_{i}"), label, u / t * 100.0)
                    .resets(exp)
                    .window(Some(30 * 86400))
                    .with_detail(Some(format!("剩余 {:.0} / {t:.0}", (t - u).max(0.0)))),
            );
        }
    }

    let plan = root["planName"]
        .as_str()
        .or_else(|| root["tier"].as_str())
        .map(str::to_string);

    Fetched {
        plan,
        source: String::new(),
        windows,
    }
}

fn extract_time_ms(v: &Value, keys: &[&str]) -> Option<i64> {
    for k in keys {
        if let Some(val) = v.get(*k) {
            if let Some(s) = val.as_str()
                && let Some(ms) = parse_rfc3339_ms(s)
            {
                return Some(ms);
            }
            if let Some(n) = as_i64(val)
                && n > 0
            {
                return Some(epoch_to_ms(n));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_flat_and_package_credits() {
        let body = json!({
            "data": {
                "planName": "Pro",
                "usedCredits": 400,
                "totalCredits": 2000,
                "expireAt": "2026-12-31T00:00:00Z",
                "resourcePackages": [
                    {"name": "团队加油包", "usedValue": 50, "limitValue": 500}
                ]
            }
        });
        let f = parse_credits(&body);
        assert_eq!(f.plan.as_deref(), Some("Pro"));
        assert_eq!(f.windows.len(), 2);
        assert_eq!(f.windows[0].used_percent, Some(20.0));
        assert_eq!(f.windows[0].detail.as_deref(), Some("剩余 1600 / 2000"));
        assert_eq!(f.windows[1].used_percent, Some(10.0));
    }
}
