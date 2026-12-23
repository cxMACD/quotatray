//! Deterministic zero-token Smart Dispatch Advisor & Adaptive Variable-Frequency Poll Governor.
//!
//! Design Rule (2A — "有事才说话"):
//! Emits `Vec<AdvisorTip>` ONLY when there is a genuinely actionable insight:
//! 1. **`"switch"` (撞墙/高燃切号建议)**: An active pool is running hot (ETA <= 60 min or used >= warn%)
//!    while another enabled cycle pool has >= 50% remaining capacity -> recommends switching heavy tasks;
//! 2. **`"harvest"` (临期余量收割提醒)**: A daily/weekly/monthly plan resets within 6 hours and still has
//!    >= 40% unused quota -> reminds the developer to run batch jobs before reset wipes it;
//! 3. **`"stale"` (网页登录态保鲜提醒)**: A stored web/Coding Plan session snapshot is >= 2 days old.

use crate::model::{ProviderSnapshot, ProviderStatus};
use crate::tray::provider_representative;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdvisorTip {
    /// "switch" | "harvest" | "stale"
    pub kind: String,
    /// "critical" | "warn" | "info"
    pub severity: String,
    pub signature: String,
    pub message_zh: String,
    pub message_en: String,
    pub target_provider_id: Option<String>,
}

fn clean_short_name(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name).trim()
}

fn fmt_dur_zh(ms: i64) -> String {
    let mins = (ms / 60_000).max(1);
    if mins < 60 {
        format!("{mins} 分钟")
    } else {
        let h = mins / 60;
        let m = mins % 60;
        if m == 0 {
            format!("{h} 小时")
        } else {
            format!("{h} 小时 {m} 分")
        }
    }
}

fn fmt_dur_en(ms: i64) -> String {
    let mins = (ms / 60_000).max(1);
    if mins < 60 {
        format!("{mins}m")
    } else {
        let h = mins / 60;
        let m = mins % 60;
        if m == 0 {
            format!("{h}h")
        } else {
            format!("{h}h {m}m")
        }
    }
}

/// Evaluates current enabled snapshots and returns at most 2 high-signal actionable tips
/// (empty when all pools are healthy and calm, occupying 0px in the UI).
pub fn evaluate_tips(snaps: &[ProviderSnapshot], warn_percent: f64, now: i64) -> Vec<AdvisorTip> {
    let mut tips: Vec<AdvisorTip> = Vec::new();

    // Find the healthiest abundant substitute cycle pool (lowest representative used%, must have >= 50% remaining)
    let mut best_alt: Option<(&ProviderSnapshot, f64, String)> = None;
    for s in snaps {
        if s.status != ProviderStatus::Ok || s.stale || s.source.contains("缓存于") {
            continue;
        }
        if let Some((rep_used, rep_lbl)) = provider_representative(&s.windows)
            && rep_used <= 50.0
        {
            match best_alt {
                None => best_alt = Some((s, rep_used, rep_lbl)),
                Some((_, prev_used, _)) if rep_used < prev_used => {
                    best_alt = Some((s, rep_used, rep_lbl));
                }
                _ => {}
            }
        }
    }

    // 1. Check for imminent burn exhaustion (ETA <= 60 min) or critical/warning pressure -> Smart Switch recommendation
    let mut hottest: Option<(&ProviderSnapshot, String, f64, Option<i64>)> = None;
    for s in snaps {
        if s.status != ProviderStatus::Ok {
            continue;
        }
        for w in &s.windows {
            let Some(used) = w.used_percent else { continue };
            let fast_eta = w.eta_exhaust_ms.filter(|&ms| ms > 0 && ms <= 60 * 60_000);
            if fast_eta.is_some() || used >= warn_percent {
                let score = used + if fast_eta.is_some() { 25.0 } else { 0.0 };
                let replace = match &hottest {
                    None => true,
                    Some((_, _, prev_used, prev_eta)) => {
                        let prev_score = *prev_used + if prev_eta.is_some() { 25.0 } else { 0.0 };
                        score > prev_score
                    }
                };
                if replace {
                    hottest = Some((s, w.label.clone(), used, fast_eta));
                }
            }
        }
    }

    if let Some((hot_snap, hot_lbl, hot_used, fast_eta)) = hottest {
        let hot_rem = (100.0 - hot_used).max(0.0).round() as i32;
        let hot_short = clean_short_name(&hot_snap.name);
        let severity = if hot_used >= 95.0 || fast_eta.is_some_and(|ms| ms <= 25 * 60_000) {
            "critical"
        } else {
            "warn"
        };

        // Check if this same provider has ANOTHER independent sub-pool with >50% remaining (e.g. Antigravity Claude exhausted while Gemini has 70% left)
        let internal_alt = provider_representative(&hot_snap.windows)
            .filter(|(rep_u, rep_l)| *rep_u <= 50.0 && rep_l != &hot_lbl);

        let eta_zh = fast_eta
            .map(|ms| format!("（按当前速率约 {}耗尽）", fmt_dur_zh(ms)))
            .unwrap_or_default();
        let eta_en = fast_eta
            .map(|ms| format!(" (~{} left at current burn)", fmt_dur_en(ms)))
            .unwrap_or_default();

        if let Some((alt_snap, alt_used, _)) = best_alt.filter(|(a, _, _)| a.id != hot_snap.id) {
            let alt_rem = (100.0 - alt_used).max(0.0).round() as i32;
            let alt_short = clean_short_name(&alt_snap.name);
            tips.push(AdvisorTip {
                kind: "switch".into(),
                severity: severity.into(),
                signature: format!("switch:{}:{hot_lbl}->{}", hot_snap.id, alt_snap.id),
                message_zh: format!(
                    "{hot_short} · {hot_lbl} 仅余 {hot_rem}%{eta_zh}，建议重任务切换至 {alt_short}（余 {alt_rem}%）"
                ),
                message_en: format!(
                    "{hot_short} ({hot_lbl}) at {hot_rem}% left{eta_en} — switch heavy tasks to {alt_short} ({alt_rem}% left)"
                ),
                target_provider_id: Some(alt_snap.id.clone()),
            });
        } else if let Some((int_used, int_lbl)) = internal_alt {
            let int_rem = (100.0 - int_used).max(0.0).round() as i32;
            tips.push(AdvisorTip {
                kind: "switch".into(),
                severity: severity.into(),
                signature: format!("switch-pool:{}:{hot_lbl}->{int_lbl}", hot_snap.id),
                message_zh: format!(
                    "{hot_short} · {hot_lbl} 余 {hot_rem}%{eta_zh}，可优先改用同端 {int_lbl}（余 {int_rem}%）"
                ),
                message_en: format!(
                    "{hot_short} ({hot_lbl}) at {hot_rem}% left{eta_en} — use {int_lbl} ({int_rem}% left)"
                ),
                target_provider_id: Some(hot_snap.id.clone()),
            });
        } else if fast_eta.is_some() || hot_used >= 90.0 {
            tips.push(AdvisorTip {
                kind: "switch".into(),
                severity: severity.into(),
                signature: format!("burn-warn:{}:{hot_lbl}", hot_snap.id),
                message_zh: format!(
                    "{hot_short} · {hot_lbl} 仅余 {hot_rem}%{eta_zh}，请注意收敛大并发开销"
                ),
                message_en: format!(
                    "{hot_short} ({hot_lbl}) down to {hot_rem}% left{eta_en} — pace heavy agent runs"
                ),
                target_provider_id: Some(hot_snap.id.clone()),
            });
        }
    }

    // 2. Use-It-Or-Lose-It Harvest Tip (< 6h until reset and >= 40% quota still unused on >= 24h cycle)
    for s in snaps {
        if tips.len() >= 2 {
            break;
        }
        if s.status != ProviderStatus::Ok || s.stale || s.source.contains("缓存于") {
            continue;
        }
        for w in &s.windows {
            let (Some(used), Some(resets_at)) = (w.used_percent, w.resets_at) else {
                continue;
            };
            if w.window_seconds.unwrap_or(0) < 86_400 {
                continue;
            }
            let rem_ms = resets_at - now;
            if rem_ms > 0 && rem_ms <= 6 * 3_600_000 && used <= 60.0 {
                let rem_pct = (100.0 - used).max(0.0).round() as i32;
                let short = clean_short_name(&s.name);
                tips.push(AdvisorTip {
                    kind: "harvest".into(),
                    severity: "info".into(),
                    signature: format!("harvest:{}:{}:{}", s.id, w.id, resets_at / 3_600_000),
                    message_zh: format!(
                        "{short}（{}）将在 {}后重置，仍余 {rem_pct}% 额度，适合现在跑重度任务",
                        w.label,
                        fmt_dur_zh(rem_ms)
                    ),
                    message_en: format!(
                        "{short} ({}) resets in {} with {rem_pct}% unused — great time for batch tasks",
                        w.label,
                        fmt_dur_en(rem_ms)
                    ),
                    target_provider_id: Some(s.id.clone()),
                });
                break;
            }
        }
    }

    // 3. Stale Web Credential Freshness Tip (only if we still have room and cached >= 2 days ago)
    if tips.is_empty() {
        for s in snaps {
            if let Some((_, after)) = s.source.split_once("缓存于 ")
                && let Some(days_str) = after.split("天前").next()
                && let Ok(days) = days_str.trim().parse::<i64>()
                && days >= 2
            {
                let short = clean_short_name(&s.name);
                tips.push(AdvisorTip {
                    kind: "stale".into(),
                    severity: "info".into(),
                    signature: format!("stale:{}:{days}", s.id),
                    message_zh: format!(
                        "{short} 登录快照已 {days} 天未更新，在常用浏览器访问一次控制台即可恢复后台实时同步"
                    ),
                    message_en: format!(
                        "{short} web snapshot is {days}d old — open its console once in your browser to refresh"
                    ),
                    target_provider_id: Some(s.id.clone()),
                });
                break;
            }
        }
    }

    tips
}

/// Computes the next background network poll interval in seconds:
/// - **Active coding burn (within last 12 min)**: `60s` fast tracking;
/// - **Standard active window**: `base_poll_minutes * 60`;
/// - **Deep idle (no quota burn for >= 45 min)**: `(base_poll_minutes * 3).clamp(8, 15) * 60`.
pub fn recommended_poll_secs(
    base_poll_minutes: u64,
    adaptive: bool,
    last_burn_ms: i64,
    now: i64,
) -> u64 {
    let base = base_poll_minutes.clamp(1, 60);
    if !adaptive {
        return base * 60;
    }
    if last_burn_ms > 0 && (now - last_burn_ms) <= 12 * 60_000 {
        return 60;
    }
    if last_burn_ms > 0 && (now - last_burn_ms) >= 45 * 60_000 {
        return (base * 3).clamp(8, 15) * 60;
    }
    base * 60
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::QuotaWindow;

    #[test]
    fn emits_nothing_when_all_pools_are_calm_and_healthy() {
        let now = 1_800_000_000_000i64;
        let snaps = vec![ProviderSnapshot {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            category: "ide".into(),
            plan: None,
            source: "local".into(),
            status: ProviderStatus::Ok,
            windows: vec![QuotaWindow::percent("Gemini:weekly", "周限 (Gemini)", 32.0)
                .resets(Some(now + 48 * 3_600_000))
                .window(Some(604_800))],
            fetched_at: now,
            stale: false,
            stale_reason: None,
        }];
        assert!(evaluate_tips(&snaps, 80.0, now).is_empty());
    }

    #[test]
    fn recommends_switching_to_abundant_alternative_when_active_pool_is_hot() {
        let now = 1_800_000_000_000i64;
        let mut hot_win = QuotaWindow::percent("5h", "5 小时窗口", 86.0);
        hot_win.burn_rate_per_hour = Some(28.0);
        hot_win.eta_exhaust_ms = Some(30 * 60_000);

        let snaps = vec![
            ProviderSnapshot {
                id: "antigravity".into(),
                name: "Antigravity".into(),
                category: "ide".into(),
                plan: None,
                source: "local".into(),
                status: ProviderStatus::Ok,
                windows: vec![hot_win],
                fetched_at: now,
                stale: false,
                stale_reason: None,
            },
            ProviderSnapshot {
                id: "volcengine-coding".into(),
                name: "火山方舟 Coding Plan".into(),
                category: "codingPlan".into(),
                plan: Some("Pro".into()),
                source: "live".into(),
                status: ProviderStatus::Ok,
                windows: vec![QuotaWindow::percent("weekly", "每周限额", 2.0)],
                fetched_at: now,
                stale: false,
                stale_reason: None,
            },
        ];

        let tips = evaluate_tips(&snaps, 80.0, now);
        assert_eq!(tips.len(), 1);
        assert_eq!(tips[0].kind, "switch");
        assert!(tips[0].message_zh.contains("火山方舟 Coding Plan"));
        assert!(tips[0].message_zh.contains("98%"));
    }

    #[test]
    fn emits_harvest_tip_when_resetting_within_6h_with_abundant_unused_quota() {
        let now = 1_800_000_000_000i64;
        let snaps = vec![ProviderSnapshot {
            id: "volcengine-coding".into(),
            name: "火山方舟 Coding Plan".into(),
            category: "codingPlan".into(),
            plan: Some("Pro".into()),
            source: "live".into(),
            status: ProviderStatus::Ok,
            windows: vec![QuotaWindow::percent("weekly", "每周限额", 25.0)
                .resets(Some(now + 3 * 3_600_000))
                .window(Some(604_800))],
            fetched_at: now,
            stale: false,
            stale_reason: None,
        }];
        let tips = evaluate_tips(&snaps, 80.0, now);
        assert_eq!(tips.len(), 1);
        assert_eq!(tips[0].kind, "harvest");
        assert!(tips[0].message_zh.contains("75%"));
    }

    #[test]
    fn adaptive_poll_accelerates_on_active_burn_and_backs_off_on_idle() {
        let now = 1_800_000_000_000i64;
        assert_eq!(recommended_poll_secs(3, true, now - 2 * 60_000, now), 60);
        assert_eq!(recommended_poll_secs(3, true, now - 20 * 60_000, now), 180);
        assert_eq!(recommended_poll_secs(3, true, now - 60 * 60_000, now), 540);
        assert_eq!(recommended_poll_secs(3, false, now - 2 * 60_000, now), 180);
    }
}
