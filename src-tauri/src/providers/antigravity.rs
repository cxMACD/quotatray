//! Google Antigravity (2.0 / IDE / CLI) quota extractor.
//!
//! Primary path (<1ms, zero network, zero quota cost): reads the local snapshot written by the
//! open-source `usage-monitor` sidecar (`cli-status-snapshot.json` / `cli_quota_fallback_cache.json`).

use super::{as_f64, as_i64, read_json, Ctx};
use crate::model::{epoch_to_ms, fmt_money, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use serde_json::Value;
use std::path::{Path, PathBuf};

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

pub async fn fetch(ctx: &Ctx) -> Result<Fetched, FetchError> {
    for path in candidate_snapshot_paths(&ctx.home) {
        if !path.exists() {
            continue;
        }
        let Ok(body) = read_json(&path) else { continue };
        let windows = parse_local_snapshot_at(&body, crate::model::now_ms());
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
    if ag_dir.exists() {
        Err(FetchError::NotConfigured(
            "已检测到 Antigravity，启用 usage-monitor 插件后即可本地零延迟同步双池额度".into(),
        ))
    } else {
        Err(FetchError::NotConfigured("未检测到 Antigravity 本地快照".into()))
    }
}

#[cfg(test)]
pub fn parse_local_snapshot(body: &Value) -> Vec<QuotaWindow> {
    // Use a fixed reference pre-reset timestamp for static unit-test fixtures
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

        // Weekly pool evaluated first so an active 100%-exhausted weekly pool prevents its paired 5h
        // window from decaying to 0% and oscillating 0% <-> 100% every time the sidecar refreshes.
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

        // 5-hour rolling pool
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
        assert_eq!(w[0].window_seconds, Some(18000));
        assert_eq!(w[2].label, "5h (Claude & GPT)");
        assert_eq!(w[2].used_percent, Some(100.0));
        assert_eq!(w[3].used_percent, Some(88.0));
    }

    #[test]
    fn parses_live_sidecar_cli_status_snapshot_format() {
        let snap = json!({
            "quotas": {
                "pools": [
                    {
                        "poolKey": "Gemini",
                        "poolLabel": "Gemini",
                        "isAvailable": true,
                        "has5h": true,
                        "hasWeekly": true,
                        "usedPct": 38.8,
                        "resetTime": "2026-12-10T06:22:58Z",
                        "weeklyUsedPct": 49.2,
                        "weeklyResetTime": "2026-12-13T05:15:01Z",
                        "cycle5h": {"tokens": 101_635_682, "costUsd": 33.48},
                        "cycleWeekly": {"tokens": 481_602_064, "costUsd": 158.12}
                    }
                ]
            }
        });
        let w = parse_local_snapshot(&snap);
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].label, "5h (Gemini)");
        assert_eq!(w[0].used_percent, Some(38.8));
        assert_eq!(w[0].detail.as_deref(), Some("101.6M ($33.48)"));
        assert!(w[0].resets_at.is_some());
        assert_eq!(w[1].label, "周限 (Gemini)");
        assert_eq!(w[1].used_percent, Some(49.2));
        assert_eq!(w[1].detail.as_deref(), Some("481.6M ($158.12)"));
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
                        "hasWeekly": false
                    }
                ]
            }
        });
        let after_reset = crate::model::parse_rfc3339_ms("2026-12-10T03:00:00Z").unwrap();
        let w = parse_local_snapshot_at(&snap, after_reset);
        assert_eq!(w[0].used_percent, Some(0.0));
        assert_eq!(w[0].resets_at, None);
    }
}
