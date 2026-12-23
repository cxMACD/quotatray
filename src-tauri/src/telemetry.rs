//! Bounded local ring-buffer time-series telemetry (`~/.quotatray/telemetry.json`).
//!
//! Tracks recent `(timestamp_ms, used_percent)` samples per `<provider>::<window>` to compute:
//! 1. **Instantaneous & Short-Term Burn Rate (`%/hour`)** over the last 15–60 minutes;
//! 2. **Real-Time Exhaustion Countdown (`eta_exhaust_ms`)** based on actual current coding intensity
//!    rather than naive 7-day static averages;
//! 3. **Compact Sparkline Series (`Vec<f64>`)** for subtle visual trend curves;
//! 4. **Last-Activity Timestamp (`last_burn_ms`)** driving Adaptive Variable-Frequency Polling.

use crate::config::{app_home_dir, atomic_write};
use crate::model::{ProviderSnapshot, ProviderStatus};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

const MAX_SAMPLES_PER_WINDOW: usize = 36;
const HEARTBEAT_INTERVAL_MS: i64 = 15 * 60_000;
const MIN_DELTA_PCT: f64 = 0.15;
const SHORT_HORIZON_MS: i64 = 20 * 60_000;
const LONG_HORIZON_MS: i64 = 65 * 60_000;
const MIN_SLOPE_SPAN_MS: i64 = 60_000;
const MIN_REPORTED_BURN_PER_HR: f64 = 0.4;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Sample {
    pub t: i64,
    pub u: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TelemetryStore {
    pub series: HashMap<String, Vec<Sample>>,
    #[serde(default)]
    pub last_burn_ms: i64,
    #[serde(skip)]
    persisted_path: Option<PathBuf>,
}

pub fn telemetry_path() -> PathBuf {
    app_home_dir().join("telemetry.json")
}

impl TelemetryStore {
    pub fn load_from_disk() -> Self {
        let path = telemetry_path();
        let mut store: Self = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        store.persisted_path = Some(path);
        store
    }

    fn persist_if_configured(&self) {
        if let Some(path) = &self.persisted_path
            && let Ok(json) = serde_json::to_string(self)
        {
            let _ = atomic_write(path, &json);
        }
    }

    /// Records current percentage points and enriches each `QuotaWindow` in-place with
    /// `burn_rate_per_hour`, `eta_exhaust_ms`, and `sparkline`.
    pub fn record_and_enrich(&mut self, snaps: &mut [ProviderSnapshot], now: i64) {
        let mut dirty = false;

        for snap in snaps.iter_mut() {
            if snap.status != ProviderStatus::Ok || snap.stale {
                continue;
            }
            for win in snap.windows.iter_mut() {
                let Some(used) = win.used_percent else {
                    continue;
                };
                if !used.is_finite() {
                    continue;
                }
                let key = format!("{}::{}", snap.id, win.id);
                let buf = self.series.entry(key).or_default();

                if let Some(last) = buf.last().copied() {
                    // Detect quota cycle reset (usage dropped by >3%) -> clear pre-reset history
                    if used + 3.0 < last.u {
                        buf.clear();
                        buf.push(Sample { t: now, u: used });
                        dirty = true;
                    } else if now >= last.t {
                        let delta = used - last.u;
                        if delta >= MIN_DELTA_PCT {
                            self.last_burn_ms = self.last_burn_ms.max(now);
                        }
                        if delta.abs() >= MIN_DELTA_PCT || (now - last.t) >= HEARTBEAT_INTERVAL_MS {
                            buf.push(Sample { t: now, u: used });
                            if buf.len() > MAX_SAMPLES_PER_WINDOW {
                                let excess = buf.len() - MAX_SAMPLES_PER_WINDOW;
                                buf.drain(0..excess);
                            }
                            dirty = true;
                        }
                    }
                } else {
                    buf.push(Sample { t: now, u: used });
                    dirty = true;
                }

                // Compute short-term (<=20m) or medium-term (<=65m) burn rate in %/hour
                if let Some((rate_hr, eta_ms)) = compute_window_burn(buf, used, now) {
                    win.burn_rate_per_hour = Some(rate_hr);
                    win.eta_exhaust_ms = eta_ms;
                } else {
                    win.burn_rate_per_hour = None;
                    win.eta_exhaust_ms = None;
                }

                // Populate up to 14 sparkline points once at least 3 samples exist and show variance or history
                if buf.len() >= 3 {
                    let start = buf.len().saturating_sub(14);
                    win.sparkline = buf[start..]
                        .iter()
                        .map(|s| (s.u * 10.0).round() / 10.0)
                        .collect();
                }
            }
        }

        if dirty {
            self.persist_if_configured();
        }
    }
}

pub fn compute_window_burn(samples: &[Sample], current_used: f64, now: i64) -> Option<(f64, Option<i64>)> {
    if samples.len() < 2 {
        return None;
    }

    // Prefer short horizon (last 20m) to capture sudden heavy multi-agent bursts; fall back to 65m.
    for horizon in [SHORT_HORIZON_MS, LONG_HORIZON_MS] {
        let cutoff = now - horizon;
        let anchor = samples
            .iter()
            .find(|s| s.t >= cutoff && (now - s.t) >= MIN_SLOPE_SPAN_MS);
        if let Some(a) = anchor {
            let dt_ms = now - a.t;
            let du = current_used - a.u;
            if dt_ms >= MIN_SLOPE_SPAN_MS && du >= 0.2 {
                let rate_per_hr = du / (dt_ms as f64 / 3_600_000.0);
                if rate_per_hr >= MIN_REPORTED_BURN_PER_HR && rate_per_hr.is_finite() {
                    let rounded_rate = (rate_per_hr * 10.0).round() / 10.0;
                    let eta = if current_used < 100.0 {
                        let rem = (100.0 - current_used).max(0.0);
                        let ms = ((rem / rate_per_hr) * 3_600_000.0).round() as i64;
                        Some(ms.max(0))
                    } else {
                        Some(0)
                    };
                    return Some((rounded_rate, eta));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::QuotaWindow;

    fn make_snap(pct: f64) -> ProviderSnapshot {
        ProviderSnapshot {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            category: "ide".into(),
            plan: None,
            source: "local".into(),
            status: ProviderStatus::Ok,
            windows: vec![QuotaWindow::percent("Gemini:5h", "5h (Gemini)", pct)],
            fetched_at: 0,
            stale: false,
            stale_reason: None,
        }
    }

    #[test]
    fn computes_short_term_burn_rate_eta_and_sparkline() {
        let mut store = TelemetryStore::default();
        let t0 = 1_800_000_000_000i64;

        let mut s1 = vec![make_snap(20.0)];
        store.record_and_enrich(&mut s1, t0);
        assert_eq!(s1[0].windows[0].burn_rate_per_hour, None);

        // 10 minutes later: +10% burned -> 60%/h burn rate!
        let mut s2 = vec![make_snap(30.0)];
        store.record_and_enrich(&mut s2, t0 + 10 * 60_000);
        assert_eq!(s2[0].windows[0].burn_rate_per_hour, Some(60.0));

        // 15 minutes from start: at 40% used (+20% in 15m = 80%/h -> 60% remaining = 45 min ETA!)
        let mut s3 = vec![make_snap(40.0)];
        store.record_and_enrich(&mut s3, t0 + 15 * 60_000);
        let w = &s3[0].windows[0];
        assert_eq!(w.burn_rate_per_hour, Some(80.0));
        assert_eq!(w.eta_exhaust_ms, Some(45 * 60_000));
        assert_eq!(w.sparkline, vec![20.0, 30.0, 40.0]);
        assert_eq!(store.last_burn_ms, t0 + 15 * 60_000);
    }

    #[test]
    fn cycle_reset_clears_old_slope_cleanly() {
        let mut store = TelemetryStore::default();
        let t0 = 1_800_000_000_000i64;

        let mut s1 = vec![make_snap(88.0)];
        store.record_and_enrich(&mut s1, t0);
        let mut s2 = vec![make_snap(95.0)];
        store.record_and_enrich(&mut s2, t0 + 5 * 60_000);
        assert!(s2[0].windows[0].burn_rate_per_hour.is_some());

        // Quota resets back to 0.0% -> clears history, zero false burn rate
        let mut s3 = vec![make_snap(0.0)];
        store.record_and_enrich(&mut s3, t0 + 10 * 60_000);
        assert_eq!(s3[0].windows[0].burn_rate_per_hour, None);
        assert!(s3[0].windows[0].sparkline.is_empty());
    }
}
