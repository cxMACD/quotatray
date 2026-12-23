//! Gemini CLI (Google Code Assist) per-model daily quota.
//!
//! Note: if `~/.gemini/oauth_creds.json` belongs to Antigravity rather than Gemini CLI and is
//! expired, we classify it cleanly as `NotConfigured` (since the dedicated `antigravity` provider
//! handles Antigravity's dual-pool quota natively without red-error noise).

use super::{as_f64, check_status, read_json, Ctx};
use crate::model::{now_ms, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use serde_json::{json, Value};

const ENDPOINT: &str = "https://cloudcode-pa.googleapis.com/v1internal";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

pub async fn fetch(ctx: &Ctx) -> Result<Fetched, FetchError> {
    let host_path = ctx.home.join(".gemini").join("oauth_creds.json");
    let (path, source_lbl) = if host_path.exists() {
        (host_path, "Code Assist retrieveUserQuota".to_string())
    } else if let Some((distro, wsl_p)) = crate::wsl::find_first_file_in_wsl(".gemini/oauth_creds.json") {
        (wsl_p, format!("Code Assist (WSL2 {distro})"))
    } else {
        return Err(FetchError::NotConfigured(
            "未检测到 Gemini CLI 登录（运行 gemini 选择 Google 登录）".into(),
        ));
    };
    let creds = read_json(&path)?;
    let token = access_token(ctx, &creds).await?;

    let load: Value = post(
        ctx,
        &token,
        "loadCodeAssist",
        &json!({
            "metadata": {"ideType": "IDE_UNSPECIFIED", "platform": "PLATFORM_UNSPECIFIED", "pluginType": "GEMINI"}
        }),
    )
    .await?;
    let project = load["cloudaicompanionProject"]
        .as_str()
        .or_else(|| load.pointer("/cloudaicompanionProject/id").and_then(Value::as_str))
        .map(str::to_string);
    let plan = load
        .pointer("/currentTier/name")
        .and_then(Value::as_str)
        .map(str::to_string);

    let mut req = json!({});
    if let Some(p) = &project {
        req["project"] = json!(p);
    }
    let quota: Value = post(ctx, &token, "retrieveUserQuota", &req).await?;
    Ok(Fetched {
        plan,
        source: source_lbl,
        windows: parse_quota(&quota),
    })
}

fn resolve_oauth_client(creds: &Value) -> Option<(String, String)> {
    let cid = creds["client_id"]
        .as_str()
        .map(str::to_string)
        .or_else(|| std::env::var("GEMINI_OAUTH_CLIENT_ID").ok())
        .filter(|s| !s.trim().is_empty())?;
    let csec = creds["client_secret"]
        .as_str()
        .map(str::to_string)
        .or_else(|| std::env::var("GEMINI_OAUTH_CLIENT_SECRET").ok())
        .filter(|s| !s.trim().is_empty())?;
    Some((cid, csec))
}

async fn access_token(ctx: &Ctx, creds: &Value) -> Result<String, FetchError> {
    let expiry = creds["expiry_date"].as_i64().unwrap_or(0);
    if let Some(t) = creds["access_token"].as_str()
        && expiry > now_ms() + 60_000
    {
        return Ok(t.to_string());
    }
    let Some((client_id, client_secret)) = resolve_oauth_client(creds) else {
        return Err(FetchError::NotConfigured(
            "当前 ~/.gemini 凭据已过期；如需单独监控 Gemini CLI 请运行 gemini 登录刷新".into(),
        ));
    };
    let refresh = creds["refresh_token"].as_str().ok_or_else(|| {
        FetchError::NotConfigured("Gemini CLI 令牌已过期，请运行 gemini 重新登录".into())
    })?;
    let resp = ctx
        .http
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("refresh_token", refresh),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await?;
    let body: Value = check_status(resp, "Google 令牌刷新").await?.json().await?;
    body["access_token"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| FetchError::Failed("Google 令牌刷新响应缺少 access_token".into()))
}

async fn post(ctx: &Ctx, token: &str, method: &str, body: &Value) -> Result<Value, FetchError> {
    let resp = ctx
        .http
        .post(format!("{ENDPOINT}:{method}"))
        .bearer_auth(token)
        .json(body)
        .send()
        .await?;
    Ok(check_status(resp, &format!("Code Assist {method}"))
        .await?
        .json()
        .await?)
}

pub fn parse_quota(body: &Value) -> Vec<QuotaWindow> {
    let Some(buckets) = body["buckets"].as_array() else { return vec![] };
    let mut out: Vec<QuotaWindow> = buckets
        .iter()
        .filter_map(|b| {
            let remaining = b.get("remainingFraction").and_then(as_f64)?;
            let model = b["modelId"].as_str().unwrap_or("unknown");
            let kind = b["tokenType"].as_str().unwrap_or("");
            let id = if kind.is_empty() {
                model.to_string()
            } else {
                format!("{model}:{kind}")
            };
            let label = match kind {
                "" | "REQUESTS" => model.to_string(),
                k => format!("{model}（{}）", k.to_lowercase()),
            };
            let resets = b["resetTime"].as_str().and_then(parse_rfc3339_ms);
            let detail = b
                .get("remainingAmount")
                .and_then(as_f64)
                .map(|a| format!("剩余 {a:.0}"));
            Some(
                QuotaWindow::percent(&id, &label, (1.0 - remaining) * 100.0)
                    .resets(resets)
                    .window(Some(86400))
                    .with_detail(detail),
            )
        })
        .collect();
    out.sort_by(|a, b| {
        b.used_percent
            .partial_cmp(&a.used_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_buckets_sorted_by_usage() {
        let body = json!({"buckets": [
            {"modelId": "gemini-2.5-flash", "tokenType": "REQUESTS", "remainingFraction": 0.9},
            {"modelId": "gemini-2.5-pro", "tokenType": "REQUESTS", "remainingFraction": 0.25, "remainingAmount": "25"}
        ]});
        let w = parse_quota(&body);
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].label, "gemini-2.5-pro");
        assert_eq!(w[0].used_percent, Some(75.0));
    }
}
