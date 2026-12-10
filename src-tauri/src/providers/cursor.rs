//! Cursor monthly plan usage & spend extractor.
//!
//! 1. Accepts a pasted browser session cookie (`WorkosCursorSessionToken=...`) or Bearer JWT
//!    configured in QuotaTray settings -> queries `GetCurrentPeriodUsage` and `usage-summary`.
//! 2. Otherwise checks local `state.vscdb` (short-lived read-only connection); if Cursor encrypted
//!    the token with `safeStorage`, reports a clean `NotConfigured` hint rather than an error banner.

use super::{as_f64, as_i64, check_status, jwt_claims, Ctx};
use crate::model::{epoch_to_ms, fmt_money, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

const CONNECT_USAGE_URL: &str =
    "https://api2.cursor.sh/aiserver.v1.DashboardService/GetCurrentPeriodUsage";
const SUMMARY_URL: &str = "https://cursor.com/api/usage-summary";
const LEGACY_URL: &str = "https://cursor.com/api/usage";

fn state_db() -> Option<PathBuf> {
    let base = dirs::config_dir()?;
    Some(
        base.join("Cursor")
            .join("User")
            .join("globalStorage")
            .join("state.vscdb"),
    )
}

enum CursorAuth {
    Bearer { jwt: String, user_id: Option<String>, membership: Option<String> },
    Cookie { cookie: String },
}

fn resolve_auth(configured_token: Option<&str>) -> Result<CursorAuth, FetchError> {
    if let Some(raw) = configured_token.map(str::trim).filter(|t| !t.is_empty()) {
        if raw.contains("WorkosCursorSessionToken=") {
            return Ok(CursorAuth::Cookie { cookie: raw.to_string() });
        }
        if let Some((uid, jwt)) = raw.split_once("::") {
            return Ok(CursorAuth::Cookie {
                cookie: format!("WorkosCursorSessionToken={uid}%3A%3A{jwt}"),
            });
        }
        if let Some((uid, jwt)) = raw.split_once("%3A%3A") {
            return Ok(CursorAuth::Cookie {
                cookie: format!("WorkosCursorSessionToken={uid}%3A%3A{jwt}"),
            });
        }
        let clean = raw.trim_start_matches("Bearer ").trim();
        let uid = jwt_claims(clean)
            .and_then(|c| c["sub"].as_str().map(str::to_string))
            .map(|s| s.rsplit('|').next().unwrap_or(&s).to_string());
        return Ok(CursorAuth::Bearer {
            jwt: clean.to_string(),
            user_id: uid,
            membership: None,
        });
    }

    let path = state_db().filter(|p| p.exists()).ok_or_else(|| {
        FetchError::NotConfigured("未检测到 Cursor".into())
    })?;
    let conn = Connection::open_with_flags(
        &path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| FetchError::Failed(format!("打开 Cursor 数据库失败: {e}")))?;
    let _ = conn.busy_timeout(Duration::from_millis(150));

    let get = |key: &str| -> Result<Option<String>, FetchError> {
        conn.query_row(
            "SELECT value FROM ItemTable WHERE key = ?1",
            [key],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| FetchError::Failed(format!("读取 Cursor 数据库失败: {e}")))
    };

    let token = get("cursorAuth/accessToken")?
        .filter(|t| !t.is_empty())
        .ok_or_else(|| FetchError::NotConfigured("Cursor 未登录".into()))?;
    let membership = get("cursorAuth/stripeMembershipType")?;
    let auth_id = get("cursorAuth/stripeMembershipAuthId")?;

    let Some(claims) = jwt_claims(&token) else {
        return Err(FetchError::NotConfigured(
            "Cursor 本地令牌已加密；在设置中粘贴一次 Session Token 即可查看月度额度".into(),
        ));
    };
    let sub = claims["sub"]
        .as_str()
        .map(str::to_string)
        .or(auth_id)
        .map(|s| s.rsplit('|').next().unwrap_or(&s).to_string());
    Ok(CursorAuth::Bearer {
        jwt: token,
        user_id: sub,
        membership,
    })
}

pub async fn fetch(ctx: &Ctx, configured_token: Option<&str>) -> Result<Fetched, FetchError> {
    let auth = tokio::task::spawn_blocking({
        let tok = configured_token.map(str::to_string);
        move || resolve_auth(tok.as_deref())
    })
    .await
    .map_err(|e| FetchError::Failed(e.to_string()))??;

    match auth {
        CursorAuth::Bearer { jwt, user_id, membership } => {
            // 1. Try Connect-RPC `GetCurrentPeriodUsage` on api2.cursor.sh
            if let Ok(resp) = ctx
                .http
                .post(CONNECT_USAGE_URL)
                .bearer_auth(&jwt)
                .json(&json!({}))
                .send()
                .await
                && resp.status().is_success()
                && let Ok(body) = resp.json::<Value>().await
            {
                let wins = parse_connect_period_usage(&body);
                if !wins.is_empty() {
                    return Ok(Fetched {
                        plan: membership,
                        source: "api2.cursor.sh GetCurrentPeriodUsage".into(),
                        windows: wins,
                    });
                }
            }

            let Some(uid) = user_id else {
                return Err(FetchError::Failed("Cursor 令牌无效或已过期".into()));
            };
            let cookie = format!("WorkosCursorSessionToken={uid}%3A%3A{jwt}");
            fetch_with_cookie(ctx, &cookie, Some(&uid), membership).await
        }
        CursorAuth::Cookie { cookie } => fetch_with_cookie(ctx, &cookie, None, None).await,
    }
}

async fn fetch_with_cookie(
    ctx: &Ctx,
    cookie: &str,
    user_id: Option<&str>,
    membership: Option<String>,
) -> Result<Fetched, FetchError> {
    let resp = ctx.http.get(SUMMARY_URL).header("Cookie", cookie).send().await?;
    if resp.status().is_success() {
        let body: Value = resp.json().await?;
        let windows = parse_summary(&body);
        if !windows.is_empty() {
            let plan = body["membershipType"]
                .as_str()
                .map(str::to_string)
                .or(membership);
            return Ok(Fetched {
                plan,
                source: "cursor.com usage-summary".into(),
                windows,
            });
        }
    }

    if let Some(uid) = user_id {
        let resp = ctx
            .http
            .get(LEGACY_URL)
            .query(&[("user", uid)])
            .header("Cookie", cookie)
            .send()
            .await?;
        let body: Value = check_status(resp, "Cursor 用量接口").await?.json().await?;
        return Ok(Fetched {
            plan: membership,
            source: "cursor.com usage".into(),
            windows: parse_legacy(&body),
        });
    }

    Err(FetchError::Failed("Cursor Session Token 无效或已过期".into()))
}

pub fn parse_connect_period_usage(body: &Value) -> Vec<QuotaWindow> {
    let mut out = vec![];
    let cycle_end = body
        .get("billingCycleEnd")
        .and_then(|v| v.as_str().and_then(parse_rfc3339_ms).or_else(|| as_i64(v).map(epoch_to_ms)));
    if let Some(plan) = body.get("planUsage") {
        let used = plan.get("totalSpend").or_else(|| plan.get("used")).and_then(as_f64);
        let limit = plan.get("limit").and_then(as_f64).filter(|&l| l > 0.0);
        if let (Some(u), Some(l)) = (used, limit) {
            out.push(
                QuotaWindow::percent("plan", "月度套餐额度", u / l * 100.0)
                    .resets(cycle_end)
                    .window(Some(30 * 86400))
                    .with_detail(Some(format!(
                        "{} / {}",
                        fmt_money("$", u / 100.0),
                        fmt_money("$", l / 100.0)
                    ))),
            );
        }
    }
    if let Some(spend) = body.get("spendLimitUsage")
        && let Some(u) = spend.get("individualSpend").or_else(|| spend.get("totalSpend")).and_then(as_f64)
        && u > 0.0
    {
        let lim = spend.get("individualLimit").and_then(as_f64).filter(|&l| l > 0.0);
        match lim {
            Some(l) => out.push(
                QuotaWindow::percent("on_demand", "按需支出限额", u / l * 100.0)
                    .resets(cycle_end)
                    .with_detail(Some(format!(
                        "{} / {}",
                        fmt_money("$", u / 100.0),
                        fmt_money("$", l / 100.0)
                    ))),
            ),
            None => out.push(QuotaWindow::balance(
                "on_demand",
                "按需支出",
                fmt_money("$", u / 100.0),
            )),
        }
    }
    out
}

pub fn parse_summary(body: &Value) -> Vec<QuotaWindow> {
    let mut out = vec![];
    let cycle_end = body["billingCycleEnd"].as_str().and_then(parse_rfc3339_ms);
    let cycle_secs = match (
        body["billingCycleStart"].as_str().and_then(parse_rfc3339_ms),
        cycle_end,
    ) {
        (Some(a), Some(b)) if b > a => Some((b - a) / 1000),
        _ => Some(30 * 86400),
    };
    for (key, id, label) in [
        ("/individualUsage/plan", "plan", "本月套餐额度"),
        ("/individualUsage/onDemand", "on_demand", "按需用量"),
    ] {
        let Some(u) = body.pointer(key) else { continue };
        if u["enabled"].as_bool() == Some(false) {
            continue;
        }
        let Some(used) = u.get("used").and_then(as_f64) else { continue };
        let limit = u.get("limit").and_then(as_f64).filter(|l| *l > 0.0);
        let detail = Some(match limit {
            Some(l) => format!(
                "{} / {}",
                fmt_money("$", used / 100.0),
                fmt_money("$", l / 100.0)
            ),
            None => fmt_money("$", used / 100.0),
        });
        let mut w = QuotaWindow::percent(id, label, limit.map(|l| used / l * 100.0).unwrap_or(0.0))
            .resets(cycle_end)
            .window(cycle_secs)
            .with_detail(detail);
        if limit.is_none() {
            w.used_percent = None;
        }
        out.push(w);
    }
    out
}

pub fn parse_legacy(body: &Value) -> Vec<QuotaWindow> {
    let start = body["startOfMonth"].as_str().and_then(parse_rfc3339_ms);
    let resets = start.map(|s| s + 30 * 86_400_000);
    let mut out = vec![];
    if let Some(map) = body.as_object() {
        for (model, v) in map {
            let Some(n) = v.get("numRequests").and_then(as_i64) else { continue };
            match v.get("maxRequestUsage").and_then(as_i64).filter(|m| *m > 0) {
                Some(max) => out.push(
                    QuotaWindow::percent(
                        model,
                        &format!("{model} 请求"),
                        n as f64 / max as f64 * 100.0,
                    )
                    .resets(resets)
                    .window(Some(30 * 86400))
                    .with_detail(Some(format!("{n} / {max}"))),
                ),
                None if n > 0 => out.push(QuotaWindow::balance(
                    model,
                    &format!("{model} 请求"),
                    format!("{n} 次"),
                )),
                None => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_connect_and_summary_payloads() {
        let connect = json!({
            "billingCycleEnd": 1798675200000i64,
            "planUsage": {"totalSpend": 1200, "limit": 2000},
            "spendLimitUsage": {"individualSpend": 350}
        });
        let w = parse_connect_period_usage(&connect);
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].used_percent, Some(60.0));
        assert_eq!(w[1].detail.as_deref(), Some("$3.50"));

        let summary = json!({
            "billingCycleStart": "2026-12-01T00:00:00Z",
            "billingCycleEnd": "2026-12-31T00:00:00Z",
            "individualUsage": {
                "plan": {"enabled": true, "used": 1500, "limit": 2000}
            }
        });
        assert_eq!(parse_summary(&summary)[0].used_percent, Some(75.0));
    }
}
