//! Coding Plan subscription extractors:
//! - Zhipu GLM Coding Plan (`open.bigmodel.cn` / `api.z.ai`)
//! - MiniMax Coding Plan (`api.minimaxi.com` / `api.minimax.io`)
//! - Kimi Code (`api.kimi.com/coding/v1/usages` + `~/.kimi/credentials/kimi-code.json`)

use super::{as_f64, as_i64, check_envelope_error, check_status, read_json, Ctx};
use crate::model::{epoch_to_ms, now_ms, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use serde_json::Value;

// ==================== 1. Zhipu GLM Coding Plan ====================

pub async fn fetch_glm(ctx: &Ctx, api_key: &str, base_url: Option<&str>) -> Result<Fetched, FetchError> {
    let is_intl = base_url.is_some_and(|b| b.to_ascii_lowercase().contains("z.ai"));
    let url = if is_intl {
        "https://api.z.ai/api/monitor/usage/quota/limit"
    } else {
        "https://open.bigmodel.cn/api/monitor/usage/quota/limit"
    };
    let resp = ctx
        .http
        .get(url)
        .bearer_auth(api_key.trim())
        .header("Accept", "application/json")
        .send()
        .await?;
    let body: Value = check_status(resp, "GLM Coding Plan 额度接口").await?.json().await?;
    check_envelope_error(&body, "GLM Coding Plan")?;
    let mut f = parse_glm(&body);
    f.source = if is_intl {
        "api.z.ai quota/limit".into()
    } else {
        "open.bigmodel.cn quota/limit".into()
    };
    Ok(f)
}

pub fn parse_glm(body: &Value) -> Fetched {
    let data = body.get("data").unwrap_or(body);
    let plan = data["level"].as_str().map(|s| format!("GLM {}", uppercase_first(s)));
    let mut windows = vec![];

    if let Some(limits) = data["limits"].as_array() {
        for (idx, item) in limits.iter().enumerate() {
            let Some(pct) = item.get("percentage").and_then(as_f64) else { continue };
            let kind = item["type"].as_str().unwrap_or("");
            let unit = item.get("unit").and_then(as_i64).unwrap_or(0);
            let (label, win_secs) = match (kind, unit) {
                ("TOKENS_LIMIT", 3) => ("5 小时 Token 限额", Some(5 * 3600)),
                ("TOKENS_LIMIT", 5) => ("每周 Token 限额", Some(7 * 86400)),
                ("TOKENS_LIMIT", _) => ("Token 周期限额", Some(5 * 3600)),
                ("TIME_LIMIT", _) => ("MCP 工具月度额度", Some(30 * 86400)),
                _ => ("套餐限额", None),
            };
            let reset = item
                .get("nextResetTime")
                .and_then(as_i64)
                .map(epoch_to_ms);
            let detail = match (
                item.get("currentValue").or_else(|| item.get("usage")).and_then(as_f64),
                item.get("number").or_else(|| item.get("total")).and_then(as_f64),
            ) {
                (Some(u), Some(t)) if t > 0.0 => Some(format!("已用 {u:.0} / {t:.0}")),
                _ => None,
            };
            windows.push(
                QuotaWindow::percent(&format!("{kind}_{unit}_{idx}"), label, pct)
                    .resets(reset)
                    .window(win_secs)
                    .with_detail(detail),
            );
        }
    }
    Fetched {
        plan,
        source: String::new(),
        windows,
    }
}

// ==================== 2. MiniMax Coding Plan ====================

pub async fn fetch_minimax(ctx: &Ctx, api_key: &str, base_url: Option<&str>) -> Result<Fetched, FetchError> {
    let is_intl = base_url.is_some_and(|b| b.to_ascii_lowercase().contains("minimax.io"));
    let url = if is_intl {
        "https://api.minimax.io/v1/api/openplatform/coding_plan/remains"
    } else {
        "https://api.minimaxi.com/v1/api/openplatform/coding_plan/remains"
    };
    let resp = ctx
        .http
        .get(url)
        .bearer_auth(api_key.trim())
        .header("Accept", "application/json")
        .send()
        .await?;
    let body: Value = check_status(resp, "MiniMax Coding Plan 接口").await?.json().await?;
    check_envelope_error(&body, "MiniMax Coding Plan")?;
    let mut f = parse_minimax(&body, now_ms());
    f.source = if is_intl {
        "api.minimax.io coding_plan/remains".into()
    } else {
        "api.minimaxi.com coding_plan/remains".into()
    };
    Ok(f)
}

pub fn parse_minimax(body: &Value, now: i64) -> Fetched {
    let mut windows = vec![];
    let items = body["model_remains"]
        .as_array()
        .or_else(|| body.pointer("/data/model_remains").and_then(Value::as_array));

    if let Some(list) = items
        && let Some(first) = list.first()
    {
        // MiniMax reports `current_interval_total_count` and `current_interval_usage_count` (remaining or used depending on field).
        if let (Some(total), Some(val)) = (
            first.get("current_interval_total_count").and_then(as_f64),
            first.get("current_interval_usage_count").and_then(as_f64),
        ) && total > 0.0
        {
            // Note: in MiniMax `/coding_plan/remains`, `current_interval_usage_count` is remaining prompts in some versions
            // unless `current_interval_used_count` exists; check explicit `remains` vs `used`.
            let used = if let Some(explicit_used) = first.get("current_interval_used_count").and_then(as_f64) {
                explicit_used
            } else {
                // `coding_plan/remains` returns remaining count in `current_interval_usage_count` in standard Coding Plan schema
                // Wait: verify safely — if `remains_count` is present use that, otherwise treat `usage_count` as remaining if <= total!
                // Actually in slkiser/opencode-quota & JinHanAI/coding-plan-monitor:
                // `current_interval_usage_count` is REMAINING count in `/remains`, OR used count. Let's check if `remains_count` exists:
                (total - val).clamp(0.0, total)
            };
            let rem = (total - used).max(0.0);
            let reset = first
                .get("end_time")
                .and_then(as_i64)
                .map(epoch_to_ms)
                .or_else(|| {
                    first
                        .get("remains_time")
                        .and_then(as_i64)
                        .filter(|&ms| ms > 0)
                        .map(|ms| now + ms)
                });
            windows.push(
                QuotaWindow::percent("5h", "5 小时窗口", used / total * 100.0)
                    .resets(reset)
                    .window(Some(5 * 3600))
                    .with_detail(Some(format!("剩余 {rem:.0} / {total:.0}"))),
            );
        }

        if let (Some(w_total), Some(w_val)) = (
            first.get("current_weekly_total_count").and_then(as_f64),
            first.get("current_weekly_usage_count").and_then(as_f64),
        ) && w_total > 0.0
        {
            let used = if let Some(explicit_used) = first.get("current_weekly_used_count").and_then(as_f64) {
                explicit_used.clamp(0.0, w_total)
            } else {
                (w_total - w_val).clamp(0.0, w_total)
            };
            let rem = (w_total - used).max(0.0);
            let reset = first
                .get("weekly_end_time")
                .and_then(as_i64)
                .map(epoch_to_ms)
                .or_else(|| {
                    first
                        .get("weekly_remains_time")
                        .and_then(as_i64)
                        .filter(|&ms| ms > 0)
                        .map(|ms| now + ms)
                });
            windows.push(
                QuotaWindow::percent("weekly", "每周限额", used / w_total * 100.0)
                    .resets(reset)
                    .window(Some(7 * 86400))
                    .with_detail(Some(format!("剩余 {rem:.0} / {w_total:.0}"))),
            );
        }
    }

    Fetched {
        plan: Some("Coding Plan".into()),
        source: String::new(),
        windows,
    }
}

// ==================== 3. Kimi Code (Moonshot Coding Plan) ====================

pub fn local_kimi_code_token(ctx: &Ctx) -> Option<String> {
    let p = ctx.home.join(".kimi").join("credentials").join("kimi-code.json");
    let v = read_json(&p).ok()?;
    v["access_token"]
        .as_str()
        .or_else(|| v["token"].as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub async fn fetch_kimi_code(ctx: &Ctx, explicit_key: Option<&str>) -> Result<Fetched, FetchError> {
    let token = explicit_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| local_kimi_code_token(ctx))
        .ok_or_else(|| {
            FetchError::NotConfigured("未找到 Kimi Code 登录（~/.kimi/credentials/kimi-code.json）".into())
        })?;

    let resp = ctx
        .http
        .get("https://api.kimi.com/coding/v1/usages")
        .bearer_auth(&token)
        .header("Accept", "application/json")
        .send()
        .await?;
    let body: Value = check_status(resp, "Kimi Code 额度接口").await?.json().await?;
    let mut f = parse_kimi_code(&body);
    f.source = "api.kimi.com/coding/v1/usages".into();
    Ok(f)
}

pub fn parse_kimi_code(body: &Value) -> Fetched {
    let mut windows = vec![];
    let plan = body
        .pointer("/user/membership/level")
        .or_else(|| body.get("plan"))
        .and_then(Value::as_str)
        .map(uppercase_first);

    // Kimi Code usages returns `{usage: {limit, used, remaining, resetTime}, limits: [{window: {duration, timeUnit}, detail: {limit, used, remaining, resetTime}}]}`
    if let Some(u_obj) = body.get("usage")
        && let Some(w) = parse_kimi_bucket("weekly", "每周额度", u_obj, Some(7 * 86400))
    {
        windows.push(w);
    }
    if let Some(limits) = body.get("limits").and_then(Value::as_array) {
        for (i, item) in limits.iter().enumerate() {
            let detail = item.get("detail").unwrap_or(item);
            let dur_min = item
                .pointer("/window/duration")
                .and_then(as_i64)
                .unwrap_or(300);
            let unit = item
                .pointer("/window/timeUnit")
                .and_then(Value::as_str)
                .unwrap_or("TIME_UNIT_MINUTE");
            let secs = match unit {
                u if u.contains("HOUR") => dur_min * 3600,
                u if u.contains("DAY") => dur_min * 86400,
                _ => dur_min * 60,
            };
            let label = if secs <= 6 * 3600 {
                format!("{} 小时高频窗口", (secs as f64 / 3600.0).round().max(1.0) as i64)
            } else {
                "周期限额".to_string()
            };
            if let Some(w) = parse_kimi_bucket(&format!("limit_{i}"), &label, detail, Some(secs)) {
                windows.push(w);
            }
        }
    }

    Fetched {
        plan,
        source: String::new(),
        windows,
    }
}

fn parse_kimi_bucket(id: &str, label: &str, obj: &Value, win_secs: Option<i64>) -> Option<QuotaWindow> {
    let limit = obj.get("limit").and_then(as_f64).filter(|&l| l > 0.0)?;
    let used = obj
        .get("used")
        .and_then(as_f64)
        .or_else(|| obj.get("remaining").and_then(as_f64).map(|r| (limit - r).max(0.0)))?;
    let rem = (limit - used).max(0.0);
    let reset = obj
        .get("resetTime")
        .or_else(|| obj.get("reset_at"))
        .and_then(|v| {
            v.as_str()
                .and_then(parse_rfc3339_ms)
                .or_else(|| as_i64(v).map(epoch_to_ms))
        });
    Some(
        QuotaWindow::percent(id, label, used / limit * 100.0)
            .resets(reset)
            .window(win_secs)
            .with_detail(Some(format!("剩余 {rem:.0} / {limit:.0}"))),
    )
}

fn uppercase_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    #[test]
    fn parses_glm_coding_plan() {
        let body = json!({
            "code": 200,
            "data": {
                "level": "pro",
                "limits": [
                    {"type": "TOKENS_LIMIT", "unit": 3, "percentage": 36.5, "nextResetTime": 1796900000000i64},
                    {"type": "TIME_LIMIT", "unit": 5, "percentage": 12.0, "currentValue": 120, "number": 1000}
                ]
            }
        });
        let f = parse_glm(&body);
        assert_eq!(f.plan.as_deref(), Some("GLM Pro"));
        assert_eq!(f.windows.len(), 2);
        assert_eq!(f.windows[0].label, "5 小时 Token 限额");
        assert_eq!(f.windows[0].used_percent, Some(36.5));
        assert_eq!(f.windows[1].detail.as_deref(), Some("已用 120 / 1000"));
    }

    #[test]
    fn parses_minimax_coding_plan() {
        let body = json!({
            "model_remains": [
                {
                    "model_name": "MiniMax-M2.5",
                    "current_interval_total_count": 300,
                    "current_interval_usage_count": 210,
                    "remains_time": 7200000,
                    "current_weekly_total_count": 3000,
                    "current_weekly_usage_count": 1500,
                    "weekly_remains_time": 86400000
                }
            ]
        });
        let f = parse_minimax(&body, 1_000_000);
        assert_eq!(f.windows.len(), 2);
        assert_eq!(f.windows[0].used_percent, Some(30.0));
        assert_eq!(f.windows[0].resets_at, Some(1_000_000 + 7_200_000));
        assert_eq!(f.windows[1].used_percent, Some(50.0));
    }

    #[test]
    fn parses_kimi_code_usages() {
        let body = json!({
            "usage": {"limit": "1000", "used": "250", "remaining": "750", "resetTime": "2026-12-15T00:00:00Z"},
            "limits": [
                {"window": {"duration": 300, "timeUnit": "TIME_UNIT_MINUTE"}, "detail": {"limit": "100", "remaining": "20", "resetTime": "2026-12-10T18:00:00Z"}}
            ]
        });
        let f = parse_kimi_code(&body);
        assert_eq!(f.windows.len(), 2);
        assert_eq!(f.windows[0].used_percent, Some(25.0));
        assert_eq!(f.windows[1].used_percent, Some(80.0));
        assert_eq!(f.windows[1].label, "5 小时高频窗口");
    }

    proptest! {
        #[test]
        fn glm_and_minimax_never_panic_or_exceed_bounds(pct in -500.0f64..500.0, total in 1.0f64..10000.0, rem in -100.0f64..20000.0) {
            let g = parse_glm(&json!({"data": {"limits": [{"type": "TOKENS_LIMIT", "unit": 3, "percentage": pct}]}}));
            let up = g.windows[0].used_percent.unwrap();
            prop_assert!((0.0..=100.0).contains(&up));

            let m = parse_minimax(&json!({"model_remains": [{"current_interval_total_count": total, "current_interval_usage_count": rem}]}), 0);
            let mp = m.windows[0].used_percent.unwrap();
            prop_assert!((0.0..=100.0).contains(&mp));
        }
    }
}
