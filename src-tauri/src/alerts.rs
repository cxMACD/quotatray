use crate::model::{ProviderSnapshot, ProviderStatus};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Alert {
    pub title: String,
    pub body: String,
}

/// Remembers the last alert level per window so each threshold fires once per cycle,
/// and fires again only after usage dropped back below it (i.e. the window reset).
#[derive(Default)]
pub struct AlertTracker {
    levels: HashMap<String, u8>,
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

impl AlertTracker {
    #[cfg(test)]
    pub fn evaluate(&mut self, snaps: &[ProviderSnapshot], warn: f64, critical: f64) -> Vec<Alert> {
        self.evaluate_localized(snaps, warn, critical, false)
    }

    pub fn evaluate_localized(
        &mut self,
        snaps: &[ProviderSnapshot],
        warn: f64,
        critical: f64,
        is_en: bool,
    ) -> Vec<Alert> {
        let mut out = vec![];
        for s in snaps {
            if s.status != ProviderStatus::Ok || s.stale {
                continue;
            }
            for w in &s.windows {
                let Some(pct) = w.used_percent else { continue };
                let key = format!("{}/{}", s.id, w.id);
                let new = level(pct, warn, critical);
                let old = self.levels.insert(key, new).unwrap_or(0);
                if new > old {
                    if is_en {
                        let head = if new == 2 { "Quota Critical" } else { "Quota Warning" };
                        out.push(Alert {
                            title: format!("{head}: {}", s.name),
                            body: format!("{} is {:.0}% used", w.label, pct),
                        });
                    } else {
                        let head = if new == 2 { "额度即将耗尽" } else { "额度用量提醒" };
                        out.push(Alert {
                            title: format!("{head}：{}", s.name),
                            body: format!("{} 已使用 {:.0}%", w.label, pct),
                        });
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::QuotaWindow;
    use proptest::prelude::*;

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

    proptest! {
        /// For any usage sequence, the number of alerts equals the number of upward level transitions.
        #[test]
        fn alerts_match_upward_transitions(seq in proptest::collection::vec(0.0f64..=100.0, 1..40)) {
            let mut t = AlertTracker::default();
            let mut prev = 0u8;
            for p in seq {
                let n = t.evaluate(&[snap(p)], 80.0, 95.0).len();
                let lv = level(p, 80.0, 95.0);
                prop_assert_eq!(n, usize::from(lv > prev));
                prev = lv;
            }
        }
    }
}
