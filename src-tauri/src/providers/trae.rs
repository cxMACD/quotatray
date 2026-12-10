//! ByteDance Trae / Trae CN / TRAE SOLO CN quota & entitlement extractor.
//!
//! 1. If a session / `Cloud-IDE-JWT` token is configured, queries `user_current_entitlement_list`
//!    for real-time Pro Fast Requests and Extra Package quotas.
//! 2. Otherwise reads Trae's local `storage.json` (`iCubeServerData://icube.cloudide`) zero-config.

use super::{as_f64, as_i64, check_envelope_error, check_status, read_json, Ctx};
use crate::model::{epoch_to_ms, FetchError, Fetched, QuotaWindow};
use serde_json::{json, Value};
use std::path::PathBuf;

fn local_storage_paths() -> Vec<(&'static str, PathBuf)> {
    let Some(roaming) = dirs::config_dir() else { return vec![] };
    [
        ("Trae CN", "Trae CN"),
        ("TRAE SOLO", "TRAE SOLO CN"),
        ("Trae", "Trae"),
    ]
    .into_iter()
    .map(|(label, dir)| {
        (
            label,
            roaming
                .join(dir)
                .join("User")
                .join("globalStorage")
                .join("storage.json"),
        )
    })
    .collect()
}

pub async fn fetch(ctx: &Ctx, token: Option<&str>, region: &str) -> Result<Fetched, FetchError> {
    if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
        return fetch_entitlement_api(ctx, tok, region).await;
    }

    for (variant, path) in local_storage_paths() {
        if !path.exists() {
            continue;
        }
        let Ok(storage) = read_json(&path) else { continue };
        if let Some(mut fetched) = parse_local_storage(&storage) {
            fetched.source = format!("{variant} 本地状态缓存");
            return Ok(fetched);
        }
    }

    Err(FetchError::NotConfigured(
        "未检测到 Trae / Trae CN 登录状态".into(),
    ))
}

async fn fetch_entitlement_api(ctx: &Ctx, token: &str, region: &str) -> Result<Fetched, FetchError> {
    let base = if region.eq_ignore_ascii_case("global") {
        "https://api.trae.ai"
    } else {
        "https://api.trae.com.cn"
    };
    let url = format!("{base}/trae/api/v1/pay/user_current_entitlement_list");
    let auth_header = if token.starts_with("Cloud-IDE-JWT ") || token.starts_with("Bearer ") {
        token.to_string()
    } else {
        format!("Cloud-IDE-JWT {token}")
    };

    let resp = ctx
        .http
        .post(&url)
        .header("Authorization", auth_header)
        .json(&json!({}))
        .send()
        .await?;
    let body: Value = check_status(resp, "Trae 额度接口").await?.json().await?;
    check_envelope_error(&body, "Trae")?;
    let mut f = parse_entitlement_api(&body);
    f.source = format!("{base} entitlement");
    Ok(f)
}

pub fn parse_entitlement_api(body: &Value) -> Fetched {
    let packs = body["user_entitlement_pack_list"]
        .as_array()
        .or_else(|| body.pointer("/data/user_entitlement_pack_list").and_then(Value::as_array));

    let mut windows = vec![];
    let mut plan = None;

    if let Some(list) = packs {
        for (idx, p) in list.iter().enumerate() {
            let detail_obj = p.get("entitlement_base_info").unwrap_or(p);
            let used = p
                .get("usage")
                .or_else(|| detail_obj.get("usage"))
                .or_else(|| p.get("fast_request_used"))
                .and_then(as_f64);
            let limit = detail_obj
                .get("quota")
                .or_else(|| detail_obj.get("fast_request_limit"))
                .or_else(|| p.get("quota"))
                .and_then(as_f64);

            let (Some(u), Some(l)) = (used, limit) else { continue };
            if l <= 0.0 {
                continue;
            }
            let pack_name = detail_obj["product_name"]
                .as_str()
                .or_else(|| detail_obj["name"].as_str())
                .unwrap_or(if idx == 0 { "Fast 请求" } else { "加油包" });
            if plan.is_none() {
                plan = Some(pack_name.to_string());
            }
            let end_ms = detail_obj
                .get("end_time")
                .or_else(|| p.get("end_time"))
                .and_then(as_i64)
                .map(epoch_to_ms);
            let start_ms = detail_obj
                .get("start_time")
                .or_else(|| p.get("start_time"))
                .and_then(as_i64)
                .map(epoch_to_ms);
            let win_secs = match (start_ms, end_ms) {
                (Some(s), Some(e)) if e > s => Some((e - s) / 1000),
                _ => Some(30 * 86400),
            };
            windows.push(
                QuotaWindow::percent(&format!("pack_{idx}"), pack_name, u / l * 100.0)
                    .resets(end_ms)
                    .window(win_secs)
                    .with_detail(Some(format!("已用 {u:.0} / {l:.0}"))),
            );
        }
    }

    Fetched {
        plan,
        source: String::new(),
        windows,
    }
}

pub fn parse_local_storage(storage: &Value) -> Option<Fetched> {
    let raw = storage["iCubeServerData://icube.cloudide"].as_str()?;
    let srv: Value = serde_json::from_str(raw).ok()?;
    let ent = &srv["entitlementInfo"];
    let op = &srv["originPayStatusData"];

    let plan = ent["identityStr"]
        .as_str()
        .or_else(|| op["user_pay_identity_str"].as_str())
        .map(str::to_string)?;

    let mut windows = vec![];
    if let Some(pct) = ent
        .pointer("/detail/fastRequestPer")
        .or_else(|| ent.pointer("/detail/fast_request_per"))
        .and_then(as_f64)
        && pct > 0.0
    {
        windows.push(QuotaWindow::percent("fast_req", "Fast 请求占用", pct));
    }

    let billing_mode = if op["is_credits_billing"].as_bool() == Some(true) {
        "Credits 模式 · 设置填 Token 可查细项余量"
    } else {
        "已登录 · 设置填 Token 可查细项余量"
    };
    if windows.is_empty() {
        windows.push(QuotaWindow::balance("status", &format!("{plan} 账号"), billing_mode));
    }

    Some(Fetched {
        plan: Some(plan),
        source: String::new(),
        windows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_entitlement_packs() {
        let body = json!({
            "user_entitlement_pack_list": [
                {
                    "usage": 150,
                    "entitlement_base_info": {
                        "product_name": "Trae Pro",
                        "quota": 600,
                        "start_time": 1796000000,
                        "end_time": 1798592000
                    }
                }
            ]
        });
        let f = parse_entitlement_api(&body);
        assert_eq!(f.plan.as_deref(), Some("Trae Pro"));
        assert_eq!(f.windows[0].used_percent, Some(25.0));
        assert_eq!(f.windows[0].detail.as_deref(), Some("已用 150 / 600"));
    }

    #[test]
    fn parses_local_storage_cache() {
        let inner = json!({
            "entitlementInfo": {"identityStr": "Free", "detail": {"fastRequestPer": 0}},
            "originPayStatusData": {"is_credits_billing": true}
        })
        .to_string();
        let st = json!({ "iCubeServerData://icube.cloudide": inner });
        let f = parse_local_storage(&st).unwrap();
        assert_eq!(f.plan.as_deref(), Some("Free"));
        assert_eq!(f.windows.len(), 1);
    }
}
