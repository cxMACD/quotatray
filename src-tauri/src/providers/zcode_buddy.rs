//! Zhipu ZCode (`~/.zcode`) & Tencent WorkBuddy / CodeBuddy (`~/.workbuddy`, `~/.codebuddy`) extractors.

use super::{as_f64, check_status, coding_plans, read_json, Ctx};
use crate::model::{FetchError, Fetched, QuotaWindow};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::time::Duration;

// ==================== 1. Zhipu ZCode ====================

pub async fn fetch_zcode(ctx: &Ctx) -> Result<Fetched, FetchError> {
    let v2_dir = ctx.home.join(".zcode").join("v2");
    if !v2_dir.exists() {
        return Err(FetchError::NotConfigured("未检测到 ZCode 客户端".into()));
    }

    // 1. Check `credentials.json` for a plaintext Coding Plan API key or Z.ai / BigModel token.
    let cred_path = v2_dir.join("credentials.json");
    if let Ok(creds) = read_json(&cred_path)
        && let Some(map) = creds.as_object()
    {
        for (k, val) in map {
            if k.contains("coding-plan") && k.ends_with(":api-key")
                && let Some(api_key) = val.as_str().map(str::trim).filter(|s| !s.is_empty() && !s.contains(':'))
            {
                let base = if k.contains("zai-") {
                    Some("https://api.z.ai")
                } else {
                    Some("https://open.bigmodel.cn")
                };
                if let Ok(mut f) = coding_plans::fetch_glm(ctx, api_key, base).await {
                    f.source = "ZCode 本地凭据直连 GLM Coding Plan".into();
                    return Ok(f);
                }
            }
        }

        // Check `coding-plan-cache.json` status if user is logged into ZCode
        let has_login = map.contains_key("oauth:zai_cn:user_info") || map.contains_key("zcodejwttoken");
        if has_login {
            let cache = read_json(&v2_dir.join("coding-plan-cache.json")).unwrap_or(Value::Null);
            let hint = parse_zcode_plan_cache(&cache);
            return Ok(Fetched {
                plan: Some("ZCode".into()),
                source: "~/.zcode/v2/coding-plan-cache.json".into(),
                windows: vec![QuotaWindow::balance("status", "GLM Coding 套餐", hint)],
            });
        }
    }

    Err(FetchError::NotConfigured("ZCode 尚未登录智谱账号".into()))
}

pub fn parse_zcode_plan_cache(cache: &Value) -> String {
    if let Some(items) = cache.pointer("/entryStatus/items").and_then(Value::as_object) {
        let mut active = 0;
        let mut not_entitled = false;
        for (_, item) in items {
            if item["status"].as_str() == Some("available") {
                active += 1;
            }
            if item["reason"].as_str() == Some("coding_plan_not_entitled") {
                not_entitled = true;
            }
        }
        if active > 0 {
            return format!("已激活 {active} 项套餐 · 设置填 Key 可查实时进度");
        }
        if not_entitled {
            return "已登录 · 当前账号未开通 Coding Plan".into();
        }
    }
    "已登录 ZCode".into()
}

// ==================== 2. Tencent CodeBuddy / WorkBuddy ====================

pub async fn fetch_codebuddy(ctx: &Ctx, token: Option<&str>) -> Result<Fetched, FetchError> {
    if let Some(tok) = token.map(str::trim).filter(|s| !s.is_empty()) {
        let resp = ctx
            .http
            .get("https://copilot.tencent.com/api/v1/billing/credits")
            .bearer_auth(tok.trim_start_matches("Bearer ").trim())
            .header("Accept", "application/json")
            .send()
            .await?;
        let body: Value = check_status(resp, "CodeBuddy Credits 接口").await?.json().await?;
        let wins = parse_codebuddy_credits(&body);
        if !wins.is_empty() {
            return Ok(Fetched {
                plan: Some("Pro".into()),
                source: "CodeBuddy Credits API".into(),
                windows: wins,
            });
        }
    }

    // Read-only local detection of WorkBuddy / CodeBuddy installation & session usage count
    let wb_db = ctx.home.join(".workbuddy-ai").join("workbuddy.db");
    if wb_db.exists()
        && let Ok(conn) = Connection::open_with_flags(
            &wb_db,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
    {
        let _ = conn.busy_timeout(Duration::from_millis(120));
        let sessions: i64 = conn
            .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
            .unwrap_or(0);
        return Ok(Fetched {
            plan: Some("WorkBuddy".into()),
            source: "~/.workbuddy-ai/workbuddy.db".into(),
            windows: vec![QuotaWindow::balance(
                "status",
                "本地工作台",
                format!("已就绪 · 累计 {sessions} 个会话"),
            )],
        });
    }

    if ctx.home.join(".codebuddy").exists() || ctx.home.join(".workbuddy").exists() {
        return Ok(Fetched {
            plan: Some("CodeBuddy".into()),
            source: "本地客户端检测".into(),
            windows: vec![QuotaWindow::balance("status", "客户端状态", "已安装并就绪")],
        });
    }

    Err(FetchError::NotConfigured(
        "未检测到 CodeBuddy / WorkBuddy".into(),
    ))
}

pub fn parse_codebuddy_credits(body: &Value) -> Vec<QuotaWindow> {
    let root = body.get("data").unwrap_or(body);
    let used = root
        .get("used")
        .or_else(|| root.get("usedCredits"))
        .and_then(as_f64);
    let total = root
        .get("total")
        .or_else(|| root.get("totalCredits"))
        .or_else(|| root.get("limit"))
        .and_then(as_f64);
    if let (Some(u), Some(t)) = (used, total)
        && t > 0.0
    {
        let rem = (t - u).max(0.0);
        return vec![
            QuotaWindow::percent("credits", "月度 Credits", u / t * 100.0)
                .window(Some(30 * 86400))
                .with_detail(Some(format!("剩余 {rem:.0} / {t:.0}"))),
        ];
    }
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_zcode_cache_and_codebuddy_credits() {
        let zc = json!({
            "entryStatus": {
                "items": {
                    "builtin:zai-coding-plan": {"status": "unavailable", "reason": "coding_plan_not_entitled"}
                }
            }
        });
        assert!(parse_zcode_plan_cache(&zc).contains("未开通"));

        let cb = json!({"data": {"usedCredits": 300, "totalCredits": 1000}});
        let w = parse_codebuddy_credits(&cb);
        assert_eq!(w[0].used_percent, Some(30.0));
        assert_eq!(w[0].detail.as_deref(), Some("剩余 700 / 1000"));
    }
}
