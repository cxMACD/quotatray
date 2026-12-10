//! API balances, relays, and custom Coding Plan accounts configured by the user.
//! Supports: glm, minimax, kimi-code, newapi/oneapi, deepseek, moonshot, openrouter, siliconflow.

use super::{as_f64, check_status, coding_plans, Ctx};
use crate::config::CustomAccount;
use crate::model::{fmt_money, FetchError, Fetched, QuotaWindow};
use serde_json::Value;

pub fn default_name(kind: &str) -> String {
    match kind {
        "glm" => "智谱 GLM Coding".into(),
        "minimax" => "MiniMax Coding".into(),
        "kimi-code" => "Kimi Code".into(),
        "aliyun" | "aliyun-coding" => "阿里云百炼 Coding".into(),
        "volcengine" | "volcengine-coding" => "火山方舟 Coding".into(),
        "deepseek" => "DeepSeek".into(),
        "moonshot" | "kimi" => "Moonshot 余额".into(),
        "openrouter" => "OpenRouter".into(),
        "siliconflow" => "硅基流动".into(),
        "newapi" | "oneapi" => "中转站".into(),
        other => other.to_string(),
    }
}

pub fn category_for(kind: &str) -> &'static str {
    match kind {
        "glm" | "minimax" | "kimi-code" | "aliyun" | "aliyun-coding" | "volcengine"
        | "volcengine-coding" => "codingPlan",
        _ => "balance",
    }
}

pub async fn fetch(ctx: &Ctx, acc: &CustomAccount) -> Result<Fetched, FetchError> {
    if acc.kind == "kimi-code" {
        return coding_plans::fetch_kimi_code(ctx, acc.resolve_key().as_deref()).await;
    }
    if acc.kind == "aliyun" || acc.kind == "aliyun-coding" {
        return coding_plans::fetch_aliyun_coding(ctx, acc.resolve_key().as_deref()).await;
    }
    if acc.kind == "volcengine" || acc.kind == "volcengine-coding" {
        return coding_plans::fetch_volcengine_coding(ctx, acc.resolve_key().as_deref()).await;
    }
    let key = acc.resolve_key().ok_or_else(|| {
        FetchError::NotConfigured("未填写 API Key（apiKey 或 apiKeyEnv）".into())
    })?;
    match acc.kind.as_str() {
        "glm" => coding_plans::fetch_glm(ctx, &key, acc.base_url.as_deref()).await,
        "minimax" => coding_plans::fetch_minimax(ctx, &key, acc.base_url.as_deref()).await,
        "deepseek" => fetch_deepseek(ctx, &key).await,
        "moonshot" | "kimi" => fetch_moonshot(ctx, &key, acc.base_url.as_deref()).await,
        "openrouter" => fetch_openrouter(ctx, &key).await,
        "siliconflow" => fetch_siliconflow(ctx, &key, acc.base_url.as_deref()).await,
        "newapi" | "oneapi" => {
            let base = acc
                .base_url
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| FetchError::NotConfigured("中转站需要填写 Base URL".into()))?;
            fetch_newapi(ctx, base, &key).await
        }
        other => Err(FetchError::NotConfigured(format!(
            "未知账户类型 \"{other}\""
        ))),
    }
}

pub async fn fetch_deepseek(ctx: &Ctx, key: &str) -> Result<Fetched, FetchError> {
    let body = get(ctx, "https://api.deepseek.com/user/balance", key, "DeepSeek 余额接口").await?;
    Ok(Fetched {
        plan: None,
        source: "api.deepseek.com/user/balance".into(),
        windows: parse_deepseek(&body),
    })
}

pub async fn fetch_moonshot(ctx: &Ctx, key: &str, base_url: Option<&str>) -> Result<Fetched, FetchError> {
    let base = base_url.unwrap_or("https://api.moonshot.cn");
    let url = format!(
        "{}/v1/users/me/balance",
        base.trim().trim_end_matches('/').trim_end_matches("/v1")
    );
    let body = get(ctx, &url, key, "Moonshot 余额接口").await?;
    Ok(Fetched {
        plan: None,
        source: "Moonshot /v1/users/me/balance".into(),
        windows: parse_moonshot(&body),
    })
}

pub async fn fetch_openrouter(ctx: &Ctx, key: &str) -> Result<Fetched, FetchError> {
    let body = get(ctx, "https://openrouter.ai/api/v1/credits", key, "OpenRouter 接口").await?;
    Ok(Fetched {
        plan: None,
        source: "openrouter.ai/api/v1/credits".into(),
        windows: parse_openrouter(&body),
    })
}

pub async fn fetch_siliconflow(ctx: &Ctx, key: &str, base_url: Option<&str>) -> Result<Fetched, FetchError> {
    let base = base_url.unwrap_or("https://api.siliconflow.cn");
    let root = normalise_v1(base);
    let body = get(ctx, &format!("{root}/user/info"), key, "硅基流动余额接口").await?;
    Ok(Fetched {
        plan: None,
        source: "siliconflow /v1/user/info".into(),
        windows: parse_siliconflow(&body),
    })
}

pub async fn fetch_newapi(ctx: &Ctx, base: &str, key: &str) -> Result<Fetched, FetchError> {
    let root = normalise_v1(base);
    let today = chrono::Utc::now().date_naive();
    let start = today - chrono::Duration::days(99);
    let sub_url = format!("{root}/dashboard/billing/subscription");
    let usage_url = format!(
        "{root}/dashboard/billing/usage?start_date={}&end_date={}",
        start.format("%Y-%m-%d"),
        (today + chrono::Duration::days(1)).format("%Y-%m-%d")
    );
    // Fetch subscription and 100-day usage concurrently in 1 RTT instead of 2 serial HTTP calls.
    let (sub_res, usage_res) = tokio::join!(
        get(ctx, &sub_url, key, "中转站额度接口"),
        get(ctx, &usage_url, key, "中转站用量接口"),
    );
    let sub = sub_res?;
    let usage = usage_res.unwrap_or(Value::Null);
    let windows = parse_newapi(&sub, &usage);
    if windows.is_empty() {
        return Err(FetchError::Failed("中转站响应未包含有效额度字段".into()));
    }
    Ok(Fetched {
        plan: None,
        source: format!("{root}/dashboard/billing"),
        windows,
    })
}

async fn get(ctx: &Ctx, url: &str, key: &str, what: &str) -> Result<Value, FetchError> {
    let resp = ctx.http.get(url).bearer_auth(key.trim()).send().await?;
    Ok(check_status(resp, what).await?.json().await?)
}

pub fn normalise_v1(base: &str) -> String {
    let b = base.trim().trim_end_matches('/');
    if b.ends_with("/v1") {
        b.to_string()
    } else {
        format!("{b}/v1")
    }
}

fn currency_symbol(c: &str) -> &'static str {
    match c {
        "CNY" => "¥",
        "USD" => "$",
        _ => "",
    }
}

pub fn parse_deepseek(body: &Value) -> Vec<QuotaWindow> {
    let mut out = vec![];
    if let Some(infos) = body["balance_infos"].as_array() {
        for info in infos {
            let cur = info["currency"].as_str().unwrap_or("");
            let Some(total) = info.get("total_balance").and_then(as_f64) else { continue };
            let mut detail = fmt_money(currency_symbol(cur), total);
            if let Some(g) = info.get("granted_balance").and_then(as_f64).filter(|g| *g > 0.0) {
                detail.push_str(&format!("（含赠金 {}）", fmt_money(currency_symbol(cur), g)));
            }
            out.push(QuotaWindow::balance(
                &format!("balance_{cur}"),
                &format!("可用余额 {cur}"),
                detail,
            ));
        }
    }
    if body["is_available"].as_bool() == Some(false) {
        out.push(QuotaWindow::percent("available", "余额已耗尽", 100.0));
    }
    out
}

pub fn parse_moonshot(body: &Value) -> Vec<QuotaWindow> {
    let d = &body["data"];
    let Some(avail) = d.get("available_balance").and_then(as_f64) else { return vec![] };
    let mut detail = fmt_money("¥", avail);
    if let Some(v) = d.get("voucher_balance").and_then(as_f64).filter(|v| *v > 0.0) {
        detail.push_str(&format!("（含券 {}）", fmt_money("¥", v)));
    }
    vec![QuotaWindow::balance("balance", "可用余额", detail)]
}

pub fn parse_openrouter(body: &Value) -> Vec<QuotaWindow> {
    let d = &body["data"];
    let (Some(total), Some(used)) = (
        d.get("total_credits").and_then(as_f64),
        d.get("total_usage").and_then(as_f64),
    ) else {
        return vec![];
    };
    let rem = (total - used).max(0.0);
    vec![QuotaWindow::credits("credits", "剩余 Credits", fmt_money("$", rem))]
}

pub fn parse_siliconflow(body: &Value) -> Vec<QuotaWindow> {
    let d = &body["data"];
    let Some(total) = d.get("totalBalance").or_else(|| d.get("balance")).and_then(as_f64) else {
        return vec![];
    };
    vec![QuotaWindow::balance("balance", "可用余额", fmt_money("¥", total))]
}

pub fn parse_newapi(sub: &Value, usage: &Value) -> Vec<QuotaWindow> {
    let limit = sub.get("hard_limit_usd").and_then(as_f64);
    let used = usage.get("total_usage").and_then(as_f64).map(|c| c / 100.0);
    match (limit, used) {
        (Some(l), Some(u)) if l >= 1_000_000.0 => vec![QuotaWindow::balance(
            "quota",
            "无限令牌额度",
            format!("已用 {}", fmt_money("$", u)),
        )],
        (Some(l), Some(u)) if l > 0.0 => vec![QuotaWindow::credits(
            "quota",
            "剩余额度",
            fmt_money("$", (l - u).max(0.0)),
        )],
        (Some(l), None) if l < 1_000_000.0 => {
            vec![QuotaWindow::balance("quota", "总额度", fmt_money("$", l))]
        }
        (None, Some(u)) => vec![QuotaWindow::balance("quota", "累计已用", fmt_money("$", u))],
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normalises_base_urls() {
        for b in ["https://x.com", "https://x.com/", "https://x.com/v1", "https://x.com/v1/ "] {
            assert_eq!(normalise_v1(b), "https://x.com/v1");
        }
    }

    #[test]
    fn parses_siliconflow_and_newapi() {
        let sf = parse_siliconflow(&json!({"data": {"totalBalance": "32.80"}}));
        assert_eq!(sf[0].detail.as_deref(), Some("¥32.80"));

        let na = parse_newapi(&json!({"hard_limit_usd": 50}), &json!({"total_usage": 1250}));
        assert_eq!(na[0].used_percent, None);
        assert_eq!(na[0].detail.as_deref(), Some("$37.50"));
    }
}
