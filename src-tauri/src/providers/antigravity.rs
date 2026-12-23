//! Google Antigravity (2.0 / IDE / CLI) real-time official quota extractor.
//!
//! Two-Tier Zero-Guesswork Architecture:
//! 1. **Tier-1 Direct Official Loopback RPC (`< 15 ms`, 100% real-time server truth)**:
//!    Discovers the active local Antigravity `language_server` / Hub daemon from
//!    `~/.gemini/{antigravity,antigravity-ide,antigravity-cli}/daemon/hub_*.json` (verifying PID
//!    liveness) and calls `RetrieveUserQuotaSummary` + `GetUserStatus` directly over `127.0.0.1`
//!    with `.no_proxy()` and `x-codeium-csrf-token`. Supports all Google AI Ultra / Pro / Team
//!    pool topologies (`Gemini`, `Gemini 4 Carbon`, `Gemini 4 Argon`, `Claude & GPT`) and Proto3
//!    omitted-zero (`remainingFraction == 0`) exhaustion detection.
//! 2. **Tier-2 Freshness-Guarded Sidecar Snapshot Fallback**:
//!    Used only when Antigravity is completely closed. Rejects snapshots older than 6 hours so a
//!    days-old `cli-status-snapshot.json` NEVER decays to a fake `100%` full quota bar.

use super::{as_f64, as_i64, read_json, Ctx};
use crate::model::{
    epoch_to_ms, fmt_money, now_ms, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Maximum age (`45 min`) of `cli-status-snapshot.json` allowed for attaching auxiliary token/cost details.
const AUX_DETAIL_MAX_AGE_MS: i64 = 45 * 60_000;
/// Maximum age (`6 hours`) of offline `cli-status-snapshot.json` fallback before declaring expired.
const OFFLINE_SNAPSHOT_MAX_AGE_MS: i64 = 6 * 3_600_000;

pub fn candidate_snapshot_paths(home: &Path) -> Vec<PathBuf> {
    let base = home.join(".gemini");
    let mut out = vec![];
    for product in ["antigravity", "antigravity-ide", "antigravity-cli"] {
        let data_dir = base
            .join(product)
            .join("sidecar_data")
            .join("usage-monitor")
            .join("panel")
            .join("data");
        out.push(data_dir.join("cli-status-snapshot.json"));
        out.push(data_dir.join("cli_quota_fallback_cache.json"));
    }
    out
}

pub fn candidate_daemon_dirs(home: &Path) -> Vec<PathBuf> {
    let base = home.join(".gemini");
    ["antigravity", "antigravity-ide", "antigravity-cli"]
        .into_iter()
        .map(|p| base.join(p).join("daemon"))
        .collect()
}

#[derive(Debug, Clone)]
struct HubCandidate {
    http_port: u16,
    https_port: u16,
    csrf_token: String,
    mtime: SystemTime,
}

fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return true;
    }
    #[cfg(windows)]
    {
        use core::ffi::c_void;
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const STILL_ACTIVE: u32 = 259;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
            fn GetExitCodeProcess(proc: *mut c_void, code: *mut u32) -> i32;
            fn CloseHandle(h: *mut c_void) -> i32;
        }

        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return false;
            }
            let mut code: u32 = 0;
            let ok = GetExitCodeProcess(h, &raw mut code);
            let _ = CloseHandle(h);
            ok != 0 && code == STILL_ACTIVE
        }
    }

    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        let rc = unsafe { kill(pid as i32, 0) };
        rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(1) // EPERM
    }
}

fn discover_live_hubs(home: &Path) -> Vec<HubCandidate> {
    let mut hubs = Vec::new();
    for dir in candidate_daemon_dirs(home) {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !fname.starts_with("hub_") || !fname.ends_with(".json") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let Ok(v) = read_json(&p) else {
                continue;
            };
            let csrf = v
                .get("csrfToken")
                .or_else(|| v.get("csrf_token"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if csrf.is_empty() {
                continue;
            }
            let pid = v.get("pid").and_then(as_i64).unwrap_or(0).max(0) as u32;
            if pid > 0 && !is_pid_alive(pid) {
                continue;
            }
            let http_port = v
                .get("httpPort")
                .or_else(|| v.get("port"))
                .and_then(as_i64)
                .unwrap_or(0)
                .clamp(0, 65535) as u16;
            let https_port = v
                .get("httpsPort")
                .and_then(as_i64)
                .unwrap_or(0)
                .clamp(0, 65535) as u16;
            if http_port == 0 && https_port == 0 {
                continue;
            }
            hubs.push(HubCandidate {
                http_port,
                https_port,
                csrf_token: csrf,
                mtime: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            });
        }
    }
    hubs.sort_by_key(|h| std::cmp::Reverse(h.mtime));
    hubs
}

async fn call_loopback_ls(
    client: &reqwest::Client,
    base_url: &str,
    csrf_token: &str,
    method: &str,
) -> Option<Value> {
    let url = format!("{base_url}/exa.language_server_pb.LanguageServerService/{method}");
    let resp = client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("x-codeium-csrf-token", csrf_token)
        .json(&json!({}))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<Value>().await.ok()
}

fn read_fresh_aux_details(home: &Path, now: i64) -> (Option<String>, HashMap<String, String>) {
    let mut details = HashMap::new();
    let mut tier = None;
    for path in candidate_snapshot_paths(home) {
        if !path.exists() {
            continue;
        }
        let Ok(body) = read_json(&path) else { continue };
        let updated_ms = snapshot_updated_ms(&body).unwrap_or(0);
        if updated_ms <= 0 || (now - updated_ms) > AUX_DETAIL_MAX_AGE_MS {
            continue;
        }
        tier = body
            .pointer("/quotas/tierLabel")
            .or_else(|| body.pointer("/tierLabel"))
            .and_then(Value::as_str)
            .map(str::to_string);
        if let Some(pools) = body
            .pointer("/quotas/pools")
            .or_else(|| body.get("pools"))
            .and_then(Value::as_array)
        {
            for p in pools {
                let name = p["poolLabel"]
                    .as_str()
                    .or_else(|| p["family"].as_str())
                    .or_else(|| p["poolKey"].as_str())
                    .unwrap_or("");
                if name.is_empty() {
                    continue;
                }
                if let Some(d5) = format_cycle_detail(&p["cycle5h"]) {
                    details.insert(format!("{name}:5h"), d5);
                }
                if let Some(dw) = format_cycle_detail(&p["cycleWeekly"]) {
                    details.insert(format!("{name}:weekly"), dw);
                }
            }
        }
        break;
    }
    (tier, details)
}

fn snapshot_updated_ms(body: &Value) -> Option<i64> {
    body.pointer("/quotas/updatedAtMs")
        .or_else(|| body.get("updatedAtMs"))
        .or_else(|| body.get("timestampMs"))
        .and_then(as_i64)
        .map(epoch_to_ms)
}

pub async fn fetch(ctx: &Ctx) -> Result<Fetched, FetchError> {
    let now = now_ms();

    // Tier-1: Direct official loopback RPC against running Antigravity LanguageServer
    let hubs = discover_live_hubs(&ctx.home);
    if !hubs.is_empty()
        && let Ok(loopback) = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_millis(600))
            .timeout(Duration::from_millis(1600))
            .build()
    {
        for hub in hubs.into_iter().take(4) {
            let mut bases = Vec::new();
            if hub.http_port > 0 {
                bases.push(format!("http://127.0.0.1:{}", hub.http_port));
            }
            if hub.https_port > 0 {
                bases.push(format!("http://127.0.0.1:{}", hub.https_port));
            }
            for base in bases {
                if let Some(quota_body) =
                    call_loopback_ls(&loopback, &base, &hub.csrf_token, "RetrieveUserQuotaSummary")
                        .await
                {
                    let mut windows = parse_official_quota_summary(&quota_body, now);
                    if !windows.is_empty() {
                        let (aux_tier, aux_details) = read_fresh_aux_details(&ctx.home, now);
                        for w in &mut windows {
                            if w.detail.is_none()
                                && let Some(d) = aux_details.get(&w.id)
                            {
                                w.detail = Some(d.clone());
                            }
                        }
                        let mut plan = extract_tier_from_status(
                            call_loopback_ls(&loopback, &base, &hub.csrf_token, "GetUserStatus")
                                .await
                                .as_ref(),
                        )
                        .or(aux_tier);
                        if plan.as_deref() == Some("") {
                            plan = None;
                        }
                        return Ok(Fetched {
                            plan,
                            source: "Antigravity 官方实时回环接口".into(),
                            windows,
                        });
                    }
                }
            }
        }
    }

    // Tier-2: Freshness-checked local snapshot fallback when Antigravity is not currently running
    let mut saw_expired_snapshot = false;
    for path in candidate_snapshot_paths(&ctx.home) {
        if !path.exists() {
            continue;
        }
        let Ok(body) = read_json(&path) else { continue };
        let file_mtime_ms = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let updated_ms = snapshot_updated_ms(&body).unwrap_or(file_mtime_ms);
        if updated_ms > 0 && (now - updated_ms) > OFFLINE_SNAPSHOT_MAX_AGE_MS {
            saw_expired_snapshot = true;
            continue;
        }
        let windows = parse_local_snapshot_at(&body, now);
        if !windows.is_empty() {
            let plan = body
                .pointer("/quotas/tierLabel")
                .or_else(|| body.pointer("/tierLabel"))
                .and_then(Value::as_str)
                .map(str::to_string);
            return Ok(Fetched {
                plan,
                source: "Antigravity 本地实时快照".into(),
                windows,
            });
        }
    }

    let ag_dir = ctx.home.join(".gemini").join("antigravity");
    if saw_expired_snapshot || ag_dir.exists() {
        Err(FetchError::NotConfigured(
            "Antigravity 当前未在运行（本地旧快照已过期，启动 Antigravity 即可秒级直连官方实时配额）".into(),
        ))
    } else {
        Err(FetchError::NotConfigured("未检测到 Antigravity 客户端".into()))
    }
}

fn extract_tier_from_status(status_body: Option<&Value>) -> Option<String> {
    let body = status_body?;
    let root = body.get("userStatus").unwrap_or(body);
    root.pointer("/userTier/name")
        .or_else(|| root.pointer("/planStatus/planInfo/planName"))
        .or_else(|| root.pointer("/planInfo/planName"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn classify_pool_label(group_name: &str, group_desc: &str, bucket_id: &str, bucket_name: &str) -> String {
    let primary = format!("{bucket_id} {bucket_name} {group_name}").to_ascii_lowercase();
    let desc = group_desc.to_ascii_lowercase();

    if primary.contains("carbon")
        || (desc.contains("carbon") && !desc.contains("flash") && !group_name.trim().eq_ignore_ascii_case("gemini models"))
    {
        return "Gemini 4 Carbon".into();
    }
    if primary.contains("argon")
        || (desc.contains("argon") && !desc.contains("flash") && !group_name.trim().eq_ignore_ascii_case("gemini models"))
    {
        return "Gemini 4 Argon".into();
    }
    if primary.contains("claude")
        || primary.contains("gpt")
        || primary.contains("3p")
        || primary.contains("third-party")
        || (!primary.contains("gemini") && (desc.contains("claude") || desc.contains("gpt")))
    {
        return "Claude & GPT".into();
    }
    if primary.contains("gemini") || desc.contains("gemini") {
        return "Gemini".into();
    }
    let clean = group_name.trim();
    if !clean.is_empty() {
        clean.to_string()
    } else {
        "Model".into()
    }
}

fn classify_bucket_window(bucket: &Value, now_ms: i64) -> &'static str {
    let w = bucket
        .get("window")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let id_name = format!(
        "{} {}",
        bucket.get("bucketId").and_then(Value::as_str).unwrap_or(""),
        bucket.get("displayName").and_then(Value::as_str).unwrap_or("")
    )
    .to_ascii_lowercase();

    if w == "5h" || w.contains("5h") || w.contains("five") || id_name.contains("5h") || id_name.contains("five hour") {
        return "5h";
    }
    if w == "weekly" || w == "7d" || w.contains("week") || id_name.contains("week") {
        return "weekly";
    }
    if let Some(reset_ms) = bucket
        .get("resetTime")
        .and_then(Value::as_str)
        .and_then(parse_rfc3339_ms)
        && reset_ms > 0
        && reset_ms <= now_ms + 6 * 3_600_000
    {
        return "5h";
    }
    "weekly"
}

fn extract_bucket_used_pct_and_reset(bucket: &Value, now_ms: i64) -> Option<(f64, Option<i64>)> {
    let reset_ms = bucket
        .get("resetTime")
        .and_then(Value::as_str)
        .and_then(parse_rfc3339_ms);

    let rem_frac = if bucket.get("disabled").and_then(Value::as_bool) == Some(true) {
        Some(0.0)
    } else if let Some(rf) = bucket.get("remainingFraction").and_then(as_f64) {
        Some(rf.clamp(0.0, 1.0))
    } else if reset_ms.is_some_and(|r| r > now_ms) {
        // Proto3 omits numeric 0.0 fields on the wire when a bucket is 100% depleted!
        Some(0.0)
    } else {
        None
    }?;

    let used_pct = ((1.0 - rem_frac).clamp(0.0, 1.0) * 1000.0).round() / 10.0;
    Some((used_pct, reset_ms))
}

/// Parses `RetrieveUserQuotaSummary` JSON directly into normalized `QuotaWindow` rows.
pub fn parse_official_quota_summary(body: &Value, now_ms: i64) -> Vec<QuotaWindow> {
    let groups = body
        .pointer("/response/groups")
        .or_else(|| body.get("groups"))
        .and_then(Value::as_array);
    let Some(groups) = groups else {
        return vec![];
    };

    #[derive(Default)]
    struct PoolAcc {
        order: usize,
        five_h: Option<(f64, Option<i64>)>,
        weekly: Option<(f64, Option<i64>)>,
    }

    let mut pools: HashMap<String, PoolAcc> = HashMap::new();
    let mut seq = 0usize;

    for g in groups {
        let g_name = g.get("displayName").and_then(Value::as_str).unwrap_or("");
        let g_desc = g.get("description").and_then(Value::as_str).unwrap_or("");
        let Some(buckets) = g.get("buckets").and_then(Value::as_array) else {
            continue;
        };
        for b in buckets {
            let b_id = b.get("bucketId").and_then(Value::as_str).unwrap_or("");
            let b_name = b.get("displayName").and_then(Value::as_str).unwrap_or("");
            let Some((used_pct, reset_ms)) = extract_bucket_used_pct_and_reset(b, now_ms) else {
                continue;
            };
            let pool_label = classify_pool_label(g_name, g_desc, b_id, b_name);
            let kind = classify_bucket_window(b, now_ms);
            let entry = pools.entry(pool_label).or_insert_with(|| {
                let o = seq;
                seq += 1;
                PoolAcc {
                    order: o,
                    ..Default::default()
                }
            });
            match kind {
                "5h" => {
                    if entry.five_h.is_none_or(|(prev_u, _)| used_pct > prev_u) {
                        entry.five_h = Some((used_pct, reset_ms));
                    }
                }
                _ => {
                    if entry.weekly.is_none_or(|(prev_u, _)| used_pct > prev_u) {
                        entry.weekly = Some((used_pct, reset_ms));
                    }
                }
            }
        }
    }

    let mut sorted_pools: Vec<(String, PoolAcc)> = pools.into_iter().collect();
    sorted_pools.sort_by_key(|(_, acc)| acc.order);

    let mut windows = Vec::new();
    for (name, acc) in sorted_pools {
        let weekly_win = acc.weekly.map(|(uw, reset)| {
            QuotaWindow::percent_expiring(
                &format!("{name}:weekly"),
                &format!("周限 ({name})"),
                uw,
                reset,
                now_ms,
            )
            .window(Some(7 * 86_400))
        });
        let weekly_exhausted = weekly_win
            .as_ref()
            .and_then(|w| w.used_percent)
            .is_some_and(|p| p >= 99.9);

        if let Some((u5, reset5)) = acc.five_h {
            let win_5h = if weekly_exhausted {
                QuotaWindow::percent(&format!("{name}:5h"), &format!("5h ({name})"), 100.0)
                    .resets(weekly_win.as_ref().and_then(|w| w.resets_at))
                    .window(Some(5 * 3600))
            } else {
                QuotaWindow::percent_expiring(
                    &format!("{name}:5h"),
                    &format!("5h ({name})"),
                    u5,
                    reset5,
                    now_ms,
                )
                .window(Some(5 * 3600))
            };
            windows.push(win_5h);
        }
        if let Some(wk) = weekly_win {
            windows.push(wk);
        }
    }

    windows
}

#[cfg(test)]
pub fn parse_local_snapshot(body: &Value) -> Vec<QuotaWindow> {
    parse_local_snapshot_at(body, 1_796_000_000_000)
}

pub fn parse_local_snapshot_at(body: &Value, now_ms: i64) -> Vec<QuotaWindow> {
    let pools = body
        .pointer("/quotas/pools")
        .or_else(|| body.get("pools"))
        .and_then(Value::as_array);
    let Some(pools) = pools else { return vec![] };

    let mut windows = vec![];
    for pool in pools {
        if pool.get("isAvailable").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        let name = pool["poolLabel"]
            .as_str()
            .or_else(|| pool["family"].as_str())
            .or_else(|| pool["poolKey"].as_str())
            .unwrap_or("Model");

        let used_wk = pool
            .get("weeklyUsedPct")
            .and_then(as_f64)
            .or_else(|| {
                pool.get("weeklyRemainingPct")
                    .and_then(as_f64)
                    .map(|r| 100.0 - r)
            })
            .or_else(|| {
                pool.get("remainingWeeklyPct")
                    .and_then(as_f64)
                    .map(|r| 100.0 - r)
            });
        let weekly_win = if pool.get("hasWeekly").and_then(Value::as_bool) != Some(false)
            && let Some(uw) = used_wk
        {
            let reset = pool
                .get("weeklyResetTime")
                .and_then(Value::as_str)
                .and_then(parse_rfc3339_ms)
                .or_else(|| pool.get("resetWeeklyMs").and_then(as_i64).map(epoch_to_ms));
            let detail = format_cycle_detail(&pool["cycleWeekly"]);
            Some(
                QuotaWindow::percent_expiring(
                    &format!("{name}:weekly"),
                    &format!("周限 ({name})"),
                    uw,
                    reset,
                    now_ms,
                )
                .window(Some(7 * 86400))
                .with_detail(detail),
            )
        } else {
            None
        };

        let weekly_exhausted = weekly_win
            .as_ref()
            .and_then(|w| w.used_percent)
            .is_some_and(|p| p >= 99.9);

        let used_5h = pool
            .get("usedPct")
            .and_then(as_f64)
            .or_else(|| pool.get("remainingPct").and_then(as_f64).map(|r| 100.0 - r))
            .or_else(|| pool.get("remaining5hPct").and_then(as_f64).map(|r| 100.0 - r));
        if pool.get("has5h").and_then(Value::as_bool) != Some(false)
            && let Some(u5) = used_5h
        {
            let reset = pool
                .get("resetTime")
                .and_then(Value::as_str)
                .and_then(parse_rfc3339_ms)
                .or_else(|| pool.get("reset5hMs").and_then(as_i64).map(epoch_to_ms));
            let detail = format_cycle_detail(&pool["cycle5h"]);
            let win_5h = if weekly_exhausted {
                QuotaWindow::percent(&format!("{name}:5h"), &format!("5h ({name})"), 100.0)
                    .resets(weekly_win.as_ref().and_then(|w| w.resets_at))
                    .window(Some(5 * 3600))
                    .with_detail(detail)
            } else {
                QuotaWindow::percent_expiring(
                    &format!("{name}:5h"),
                    &format!("5h ({name})"),
                    u5,
                    reset,
                    now_ms,
                )
                .window(Some(5 * 3600))
                .with_detail(detail)
            };
            windows.push(win_5h);
        }

        if let Some(wk) = weekly_win {
            windows.push(wk);
        }
    }
    windows
}

fn format_cycle_detail(cycle: &Value) -> Option<String> {
    if !cycle.is_object() {
        return None;
    }
    let tokens = cycle.get("tokens").and_then(as_f64).filter(|&t| t > 0.0);
    let cost = cycle.get("costUsd").and_then(as_f64).filter(|&c| c > 0.0);
    match (tokens, cost) {
        (Some(t), Some(c)) => Some(format!("{} ({})", fmt_tokens(t), fmt_money("$", c))),
        (Some(t), None) => Some(fmt_tokens(t)),
        (None, Some(c)) => Some(fmt_money("$", c)),
        (None, None) => None,
    }
}

fn fmt_tokens(t: f64) -> String {
    if t >= 1_000_000_000.0 {
        format!("{:.2}B", t / 1_000_000_000.0)
    } else if t >= 1_000_000.0 {
        format!("{:.1}M", t / 1_000_000.0)
    } else if t >= 1_000.0 {
        format!("{:.1}K", t / 1_000.0)
    } else {
        format!("{t:.0}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_official_retrieve_user_quota_summary_and_proto3_omitted_zero() {
        let now = parse_rfc3339_ms("2026-12-23T06:00:00Z").unwrap();
        let rpc = json!({
            "response": {
                "groups": [
                    {
                        "displayName": "Gemini Models",
                        "description": "Gemini Neon, Gemini Carbon",
                        "buckets": [
                            {
                                "bucketId": "gemini-weekly",
                                "displayName": "Weekly Limit Remaining",
                                "window": "weekly",
                                "remainingFraction": 0.397822,
                                "resetTime": "2026-12-27T05:15:01Z"
                            },
                            {
                                "bucketId": "gemini-5h",
                                "displayName": "Five Hour Limit Remaining",
                                "window": "5h",
                                "remainingFraction": 0.988345,
                                "resetTime": "2026-12-23T07:15:26Z"
                            }
                        ]
                    },
                    {
                        "displayName": "Claude and GPT models",
                        "buckets": [
                            {
                                "bucketId": "3p-weekly",
                                "window": "weekly",
                                "resetTime": "2026-12-28T00:00:00Z"
                            }
                        ]
                    }
                ]
            }
        });
        let wins = parse_official_quota_summary(&rpc, now);
        assert_eq!(wins.len(), 3);
        assert_eq!(wins[0].id, "Gemini:5h");
        assert_eq!(wins[0].used_percent, Some(1.2));
        assert_eq!(wins[1].id, "Gemini:weekly");
        assert_eq!(wins[1].used_percent, Some(60.2));
        // Proto3 omitted `remainingFraction` with future `resetTime` -> 100% depleted!
        assert_eq!(wins[2].id, "Claude & GPT:weekly");
        assert_eq!(wins[2].used_percent, Some(100.0));
    }

    #[test]
    fn parses_dual_pool_snapshot() {
        let snap = json!({
            "quotas": {
                "updatedAtMs": 1796880398939i64,
                "pools": [
                    {"poolKey": "Gemini", "family": "Gemini", "remaining5hPct": 72, "remainingWeeklyPct": 54, "reset5hMs": 1796883778000i64, "resetWeeklyMs": 1797138901000i64},
                    {"poolKey": "Claude & GPT", "family": "Claude & GPT", "remaining5hPct": 0, "remainingWeeklyPct": 12, "reset5hMs": 1796883672000i64, "resetWeeklyMs": 1797441788000i64}
                ]
            }
        });
        let w = parse_local_snapshot(&snap);
        assert_eq!(w.len(), 4);
        assert_eq!(w[0].label, "5h (Gemini)");
        assert_eq!(w[0].used_percent, Some(28.0));
        assert_eq!(w[2].label, "5h (Claude & GPT)");
        assert_eq!(w[2].used_percent, Some(100.0));
        assert_eq!(w[3].used_percent, Some(88.0));
    }

    #[test]
    fn decays_expired_antigravity_pool_to_zero() {
        let snap = json!({
            "quotas": {
                "pools": [
                    {
                        "poolKey": "Gemini",
                        "poolLabel": "Gemini",
                        "usedPct": 92.5,
                        "resetTime": "2026-12-10T01:00:00Z",
                        "weeklyUsedPct": 40.0,
                        "weeklyResetTime": "2026-12-15T00:00:00Z"
                    }
                ]
            }
        });
        let after_5h_reset = parse_rfc3339_ms("2026-12-10T02:00:00Z").unwrap();
        let w = parse_local_snapshot_at(&snap, after_5h_reset);
        assert_eq!(w[0].used_percent, Some(0.0));
        assert_eq!(w[1].used_percent, Some(40.0));
    }
}
