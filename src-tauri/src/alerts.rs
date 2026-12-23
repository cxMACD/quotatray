use crate::config::{app_home_dir, atomic_write};
use crate::model::{now_ms, ProviderSnapshot, ProviderStatus};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Minimum silence window before the exact same alert key can fire at the same level again,
/// preventing 5-minute notification oscillation when a sub-window timestamp refreshes while weekly is depleted.
const SAME_LEVEL_COOLDOWN_MS: i64 = 12 * 3600 * 1000;
/// Hysteresis margin: usage must drop below `warn - HYSTERESIS_PCT` before re-arming a new cycle.
const HYSTERESIS_PCT: f64 = 5.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Alert {
    pub title: String,
    pub body: String,
    pub push_remote: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct AlertEntry {
    level: u8,
    last_fired_ms: i64,
    #[serde(default)]
    was_exhausted: bool,
}

/// Remembers alert levels per provider/pool across restarts (`~/.quotatray/alerts-state.json`),
/// coalescing `5h` and `weekly` windows of the same model pool (e.g. Antigravity `Claude & GPT`)
/// so an exhausted pool notifies AT MOST ONCE per reset cycle and never nags every 5 minutes.
#[derive(Default, Serialize, Deserialize)]
pub struct AlertTracker {
    entries: HashMap<String, AlertEntry>,
    #[serde(skip)]
    persisted_path: Option<PathBuf>,
    #[serde(skip)]
    seeded_boot: bool,
}

pub fn alerts_state_path() -> PathBuf {
    app_home_dir().join("alerts-state.json")
}

pub fn level(pct: f64, warn: f64, critical: f64) -> u8 {
    if pct >= critical {
        2
    } else if pct >= warn {
        1
    } else {
        0
    }
}

fn pool_alert_key(provider_id: &str, window_id: &str) -> String {
    if let Some((pool, _)) = window_id.split_once(':') {
        format!("{provider_id}/{pool}")
    } else {
        format!("{provider_id}/{window_id}")
    }
}

impl AlertTracker {
    pub fn load_from_disk() -> Self {
        let path = alerts_state_path();
        let mut me: Self = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        me.persisted_path = Some(path);
        me
    }

    fn persist_if_configured(&self) {
        if let Some(path) = &self.persisted_path
            && let Ok(json) = serde_json::to_string(self)
        {
            let _ = atomic_write(path, &json);
        }
    }

    #[cfg(test)]
    pub fn evaluate(&mut self, snaps: &[ProviderSnapshot], warn: f64, critical: f64) -> Vec<Alert> {
        self.evaluate_at(snaps, warn, critical, false, false, 1_800_000_000_000)
    }

    pub fn evaluate_localized(
        &mut self,
        snaps: &[ProviderSnapshot],
        warn: f64,
        critical: f64,
        is_en: bool,
        notify_recovery: bool,
    ) -> Vec<Alert> {
        let is_initial_disk_boot = self.persisted_path.is_some() && !self.seeded_boot;
        self.seeded_boot = true;
        let now = now_ms();

        // On initial app launch, silently record any ALREADY-100%-exhausted pool into state
        // so starting or restarting QuotaTray never pops up duplicate notifications for an old exhausted pool.
        if is_initial_disk_boot {
            let mut seeded_any = false;
            for s in snaps {
                if s.status != ProviderStatus::Ok {
                    continue;
                }
                for w in &s.windows {
                    if let Some(pct) = w.used_percent
                        && pct >= 99.5
                    {
                        let key = pool_alert_key(&s.id, &w.id);
                        self.entries.entry(key).or_insert(AlertEntry {
                            level: 2,
                            last_fired_ms: now,
                            was_exhausted: true,
                        });
                        seeded_any = true;
                    }
                }
            }
            if seeded_any {
                self.persist_if_configured();
            }
        }

        let fired = self.evaluate_at(snaps, warn, critical, is_en, notify_recovery, now);
        if !fired.is_empty() {
            self.persist_if_configured();
        }
        fired
    }

    pub fn evaluate_at(
        &mut self,
        snaps: &[ProviderSnapshot],
        warn: f64,
        critical: f64,
        is_en: bool,
        notify_recovery: bool,
        now: i64,
    ) -> Vec<Alert> {
        let mut out = vec![];
        let mut dirty = false;

        for s in snaps {
            if s.status != ProviderStatus::Ok || s.stale {
                continue;
            }
            // Coalesce windows sharing the same pool key (`Gemini:5h` + `Gemini:weekly` -> `antigravity/Gemini`)
            // by taking the highest usage % within that pool.
            let mut grouped: Vec<(String, String, f64)> = Vec::new();
            for w in &s.windows {
                let Some(pct) = w.used_percent else { continue };
                let key = pool_alert_key(&s.id, &w.id);
                if let Some(existing) = grouped.iter_mut().find(|(k, _, _)| k == &key) {
                    if pct > existing.2 {
                        existing.1 = w.label.clone();
                        existing.2 = pct;
                    }
                } else {
                    grouped.push((key, w.label.clone(), pct));
                }
            }

            for (key, label, pct) in grouped {
                let new_lv = level(pct, warn, critical);
                let entry = self.entries.entry(key).or_default();
                let old_lv = entry.level;
                if pct >= 99.0 && !entry.was_exhausted {
                    entry.was_exhausted = true;
                    dirty = true;
                }

                if new_lv > old_lv {
                    let cooled_down = entry.last_fired_ms == 0
                        || (now - entry.last_fired_ms) >= SAME_LEVEL_COOLDOWN_MS
                        || new_lv > 1 && old_lv == 1;
                    entry.level = new_lv;
                    dirty = true;
                    if cooled_down {
                        entry.last_fired_ms = now;
                        if is_en {
                            let head = if new_lv == 2 {
                                "Quota Critical"
                            } else {
                                "Quota Warning"
                            };
                            out.push(Alert {
                                title: format!("{head}: {}", s.name),
                                body: format!("{label} is {pct:.0}% used"),
                                push_remote: new_lv == 2,
                            });
                        } else {
                            let head = if new_lv == 2 {
                                "额度耗尽 / 限流告警"
                            } else {
                                "额度用量提醒"
                            };
                            out.push(Alert {
                                title: format!("{head}：{}", s.name),
                                body: format!("{label} 已使用 {pct:.0}%"),
                                push_remote: new_lv == 2,
                            });
                        }
                    }
                } else if new_lv < old_lv {
                    // Require dropping cleanly below threshold with hysteresis before re-arming!
                    let reset_threshold = if new_lv == 0 {
                        (warn - HYSTERESIS_PCT).max(0.0)
                    } else {
                        (critical - HYSTERESIS_PCT).max(warn)
                    };
                    if pct <= reset_threshold {
                        let recovered_from_throttle = entry.was_exhausted && pct <= 80.0;
                        entry.level = new_lv;
                        if new_lv == 0 {
                            entry.last_fired_ms = 0;
                        }
                        if recovered_from_throttle {
                            entry.was_exhausted = false;
                            if notify_recovery {
                                let rem_pct = (100.0 - pct).max(0.0);
                                if is_en {
                                    out.push(Alert {
                                        title: format!("Quota Unblocked: {}", s.name),
                                        body: format!("{label} is now unlocked ({rem_pct:.0}% available)"),
                                        push_remote: true,
                                    });
                                } else {
                                    out.push(Alert {
                                        title: format!("限流已解除 · 额度回血：{}", s.name),
                                        body: format!("{label} 已恢复可用（当前剩余 {rem_pct:.0}%），可继续执行任务"),
                                        push_remote: true,
                                    });
                                }
                            }
                        }
                        dirty = true;
                    }
                }
            }

            // Use-It-Or-Lose-It Harvest Alert: once per daily/weekly/monthly reset cycle when <6h left and >=40% quota unused.
            for w in &s.windows {
                let (Some(pct), Some(resets_at)) = (w.used_percent, w.resets_at) else {
                    continue;
                };
                if w.window_seconds.unwrap_or(0) < 86_400 {
                    continue;
                }
                let rem_ms = resets_at - now;
                if rem_ms > 0 && rem_ms <= 6 * 3_600_000 && pct <= 60.0 {
                    let cycle_bucket = resets_at / 3_600_000;
                    let h_key = format!("harvest:{}/{}@{cycle_bucket}", s.id, w.id);
                    let entry = self.entries.entry(h_key).or_default();
                    if entry.level == 0 {
                        entry.level = 1;
                        entry.last_fired_ms = now;
                        dirty = true;
                        let rem_pct = (100.0 - pct).max(0.0);
                        let hrs = (rem_ms as f64 / 3_600_000.0).max(0.1);
                        let dur = if hrs >= 1.0 {
                            if is_en {
                                format!("{:.1}h", hrs)
                            } else {
                                format!("{:.1} 小时", hrs)
                            }
                        } else {
                            let mins = (rem_ms / 60_000).max(1);
                            if is_en {
                                format!("{mins}m")
                            } else {
                                format!("{mins} 分钟")
                            }
                        };
                        if is_en {
                            out.push(Alert {
                                title: format!("Unused Quota Resetting Soon: {}", s.name),
                                body: format!("{} resets in {dur} with {rem_pct:.0}% still unused", w.label),
                                push_remote: false,
                            });
                        } else {
                            out.push(Alert {
                                title: format!("临期富余额度提醒：{}", s.name),
                                body: format!("{} 将在 {dur}后重置，仍余 {rem_pct:.0}% 额度可用", w.label),
                                push_remote: false,
                            });
                        }
                    }
                }
            }
        }

        if dirty {
            self.persist_if_configured();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::QuotaWindow;

    fn snap(pct: f64) -> ProviderSnapshot {
        ProviderSnapshot {
            id: "claude".into(),
            name: "Claude Code".into(),
            category: "cli".into(),
            plan: None,
            source: String::new(),
            status: ProviderStatus::Ok,
            windows: vec![QuotaWindow::percent("five_hour", "5 小时窗口", pct)],
            fetched_at: 0,
            stale: false,
            stale_reason: None,
        }
    }

    #[test]
    fn fires_once_per_level_and_rearms_after_reset() {
        let mut t = AlertTracker::default();
        assert!(t.evaluate(&[snap(50.0)], 80.0, 95.0).is_empty());
        assert_eq!(t.evaluate(&[snap(85.0)], 80.0, 95.0).len(), 1);
        assert!(t.evaluate(&[snap(90.0)], 80.0, 95.0).is_empty());
        assert_eq!(t.evaluate(&[snap(99.0)], 80.0, 95.0).len(), 1);
        assert!(t.evaluate(&[snap(100.0)], 80.0, 95.0).is_empty());
        assert!(t.evaluate(&[snap(3.0)], 80.0, 95.0).is_empty());
        assert_eq!(t.evaluate(&[snap(82.0)], 80.0, 95.0).len(), 1);
    }

    #[test]
    fn antigravity_exhausted_claude_pool_never_spams_every_5_minutes() {
        let mut t = AlertTracker::default();
        let make_ag = |five_h_pct: f64| ProviderSnapshot {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            category: "ide".into(),
            plan: None,
            source: String::new(),
            status: ProviderStatus::Ok,
            windows: vec![
                QuotaWindow::percent("Gemini:5h", "5h (Gemini)", 30.0),
                QuotaWindow::percent("Gemini:weekly", "周限 (Gemini)", 68.0),
                QuotaWindow::percent("Claude & GPT:5h", "5h (Claude & GPT)", five_h_pct),
                QuotaWindow::percent("Claude & GPT:weekly", "周限 (Claude & GPT)", 100.0),
            ],
            fetched_at: 0,
            stale: false,
            stale_reason: None,
        };
        let t0 = 1_800_000_000_000i64;
        // Fires AT MOST 1 alert for the Claude & GPT pool (not 2 separate alerts for 5h + weekly!)
        assert_eq!(t.evaluate_at(&[make_ag(100.0)], 80.0, 95.0, false, false, t0).len(), 1);
        // Even if 5h fluctuates 0% -> 100% 5 minutes later while weekly is still 100%, ZERO spam!
        assert!(t.evaluate_at(&[make_ag(0.0)], 80.0, 95.0, false, false, t0 + 300_000).is_empty());
        assert!(t.evaluate_at(&[make_ag(100.0)], 80.0, 95.0, false, false, t0 + 600_000).is_empty());
    }

    #[test]
    fn fires_recovery_alarm_when_throttled_pool_unlocks() {
        let mut t = AlertTracker::default();
        let t0 = 1_800_000_000_000i64;
        let a1 = t.evaluate_at(&[snap(100.0)], 80.0, 95.0, false, true, t0);
        assert_eq!(a1.len(), 1);
        assert!(a1[0].push_remote);
        let a2 = t.evaluate_at(&[snap(0.0)], 80.0, 95.0, false, true, t0 + 1_800_000);
        assert_eq!(a2.len(), 1);
        assert!(a2[0].title.contains("限流已解除"));
        assert!(a2[0].push_remote);
    }
}
