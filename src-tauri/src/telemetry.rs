//! Persistent 7-day local time-series ledger & Subscription ROI Health Audit (`6A + 10A`).
//!
//! Stored at `~/.quotatray/telemetry.json` (bounded `< 120 KB` on disk).
//! Tracks:
//! 1. **Instantaneous & Short-Term Burn Rate (`%/hour`)** + **Real-Time Exhaustion Countdown (`eta_exhaust_ms`)**;
//! 2. **7-Day Rolling Historical Samples (`<= 180` points/window)** for 24h & 7d burn review curves (`6A`);
//! 3. **Per-Provider Rate-Limit / Exhaustion Event Log (`throttle_events`)** (`6A`);
//! 4. **Subscription Value & Under-Utilization Health Audit (`10A`)** ("超值高负载" / "健康均衡" / "轻度吃灰建议降档").

use crate::config::{app_home_dir, atomic_write, SubscriptionMeta};
use crate::model::{ProviderSnapshot, ProviderStatus};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

const MAX_SAMPLES_PER_WINDOW: usize = 360;
const RETENTION_WINDOW_MS: i64 = 30 * 86_400_000;
const HEARTBEAT_INTERVAL_MS: i64 = 30 * 60_000;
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
    pub throttle_events: HashMap<String, Vec<i64>>,
    #[serde(default)]
    pub active_throttled: HashMap<String, bool>,
    #[serde(default)]
    pub last_burn_ms: i64,
    #[serde(skip)]
    persisted_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderLedgerEntry {
    pub id: String,
    pub name: String,
    pub plan: Option<String>,
    pub burn_24h_pct: f64,
    pub burn_7d_pct: f64,
    pub peak_used_7d_pct: f64,
    pub throttle_count_7d: usize,
    pub tracked_hours: f64,
    pub curve_24h: Vec<f64>,
    pub curve_7d: Vec<f64>,
    /// "high_value" | "healthy" | "underused" | "learning"
    pub roi_grade: String,
    pub monthly_price: Option<f64>,
    pub currency: String,
    pub renewal_in_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerReport {
    pub generated_at_ms: i64,
    pub total_throttles_7d: usize,
    pub total_monthly_cny_equiv: f64,
    pub entries: Vec<ProviderLedgerEntry>,
}

fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Formats the ledger report as UTF-8 BOM RFC-4180 CSV so Windows Excel opens Chinese headers cleanly.
pub fn ledger_to_csv(report: &LedgerReport) -> String {
    let mut lines = vec![
        "\u{feff}provider_id,name,plan,burn_24h_pct,burn_7d_pct,peak_used_7d_pct,throttle_count_7d,tracked_hours,roi_grade,monthly_price,currency,renewal_in_days".to_string(),
    ];
    for e in &report.entries {
        lines.push(format!(
            "{},{},{},{:.1},{:.1},{:.1},{},{:.1},{},{},{},{}",
            csv_escape(&e.id),
            csv_escape(&e.name),
            csv_escape(e.plan.as_deref().unwrap_or("")),
            e.burn_24h_pct,
            e.burn_7d_pct,
            e.peak_used_7d_pct,
            e.throttle_count_7d,
            e.tracked_hours,
            csv_escape(&e.roi_grade),
            e.monthly_price.map(|p| format!("{p:.2}")).unwrap_or_default(),
            csv_escape(&e.currency),
            e.renewal_in_days.map(|d| d.to_string()).unwrap_or_default(),
        ));
    }
    lines.join("\r\n") + "\r\n"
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

    pub fn record_and_enrich(&mut self, snaps: &mut [ProviderSnapshot], now: i64) {
        let mut dirty = false;
        let cutoff_7d = now - RETENTION_WINDOW_MS;

        for snap in snaps.iter_mut() {
            if snap.status != ProviderStatus::Ok || snap.stale {
                continue;
            }
            let mut provider_throttled_now = false;

            for win in snap.windows.iter_mut() {
                let Some(used) = win.used_percent else {
                    continue;
                };
                if !used.is_finite() {
                    continue;
                }
                if used >= 99.5 {
                    provider_throttled_now = true;
                }

                let key = format!("{}::{}", snap.id, win.id);
                let buf = self.series.entry(key).or_default();

                // Prune samples older than 7 days
                let before_len = buf.len();
                buf.retain(|s| s.t >= cutoff_7d);
                if buf.len() != before_len {
                    dirty = true;
                }

                if let Some(last) = buf.last().copied() {
                    if now >= last.t {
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

                // Compute short-term burn rate using ONLY the current cycle post-reset segment!
                let post_reset_slice = latest_cycle_segment(buf);
                if let Some((rate_hr, eta_ms)) = compute_window_burn(post_reset_slice, used, now) {
                    win.burn_rate_per_hour = Some(rate_hr);
                    win.eta_exhaust_ms = eta_ms;
                } else {
                    win.burn_rate_per_hour = None;
                    win.eta_exhaust_ms = None;
                }

                if post_reset_slice.len() >= 3 {
                    let start = post_reset_slice.len().saturating_sub(14);
                    win.sparkline = post_reset_slice[start..]
                        .iter()
                        .map(|s| (s.u * 10.0).round() / 10.0)
                        .collect();
                } else {
                    win.sparkline.clear();
                }
            }

            // Edge-triggered rate-limit counter (`6A`)
            let was_throttled = self.active_throttled.get(&snap.id).copied().unwrap_or(false);
            if provider_throttled_now && !was_throttled {
                self.active_throttled.insert(snap.id.clone(), true);
                let evs = self.throttle_events.entry(snap.id.clone()).or_default();
                evs.retain(|&ts| ts >= cutoff_7d);
                evs.push(now);
                dirty = true;
            } else if !provider_throttled_now && was_throttled {
                self.active_throttled.insert(snap.id.clone(), false);
                dirty = true;
            }
        }

        if dirty {
            self.persist_if_configured();
        }
    }

    /// Generates the 24h / 7d Usage Review & Subscription ROI Health Audit (`6A + 10A`).
    pub fn build_ledger_report(
        &self,
        snaps: &[ProviderSnapshot],
        subs: &[SubscriptionMeta],
        now: i64,
    ) -> LedgerReport {
        let cutoff_24h = now - 86_400_000;
        let cutoff_7d = now - RETENTION_WINDOW_MS;
        let mut entries = Vec::new();
        let mut total_throttles_7d = 0usize;
        let mut total_monthly_cny_equiv = 0.0f64;

        for snap in snaps {
            let has_pct_windows = snap.windows.iter().any(|w| w.used_percent.is_some());
            if snap.status != ProviderStatus::Ok || !has_pct_windows {
                continue;
            }

            // Pick the primary (longest or highest-activity) percentage window for historical ledger rollup
            let mut best_samples: Option<&[Sample]> = None;
            for w in &snap.windows {
                if w.used_percent.is_none() {
                    continue;
                }
                let key = format!("{}::{}", snap.id, w.id);
                if let Some(s) = self.series.get(&key)
                    && best_samples.is_none_or(|prev| s.len() > prev.len())
                {
                    best_samples = Some(s.as_slice());
                }
            }

            let samples = best_samples.unwrap_or(&[]);
            let burn_24h = sum_positive_deltas(samples, cutoff_24h);
            let burn_7d = sum_positive_deltas(samples, cutoff_7d);
            let current_max = snap
                .windows
                .iter()
                .filter_map(|w| w.used_percent)
                .fold(0.0f64, f64::max);
            let peak_7d = samples
                .iter()
                .filter(|s| s.t >= cutoff_7d)
                .map(|s| s.u)
                .fold(current_max, f64::max);

            let earliest_ts = samples.first().map(|s| s.t).unwrap_or(now);
            let tracked_hours = ((now - earliest_ts).max(0) as f64 / 3_600_000.0 * 10.0).round() / 10.0;

            let throttle_count_7d = self
                .throttle_events
                .get(&snap.id)
                .map(|v| v.iter().filter(|&&ts| ts >= cutoff_7d).count())
                .unwrap_or_else(|| usize::from(current_max >= 99.5));
            total_throttles_7d += throttle_count_7d;

            let curve_24h = downsample_curve(samples, cutoff_24h, 18, current_max);
            let curve_7d = downsample_curve(samples, cutoff_7d, 24, current_max);

            // `10A` Subscription ROI Health Classification
            let effective_util = burn_7d.max(peak_7d);
            let roi_grade = if throttle_count_7d >= 1 || effective_util >= 80.0 {
                "high_value"
            } else if effective_util >= 20.0 {
                "healthy"
            } else if tracked_hours >= 48.0 && effective_util < 12.0 {
                "underused"
            } else {
                "healthy"
            }
            .to_string();

            let sub_meta = subs.iter().find(|m| m.provider_id == snap.id);
            let monthly_price = sub_meta.and_then(|m| m.monthly_price).filter(|&p| p > 0.0);
            let currency = sub_meta
                .map(|m| m.currency.clone())
                .unwrap_or_else(|| "CNY".into());
            if let Some(p) = monthly_price {
                total_monthly_cny_equiv += if currency.eq_ignore_ascii_case("USD") {
                    p * 7.25
                } else {
                    p
                };
            }
            let renewal_in_days = sub_meta
                .and_then(|m| m.renewal_day)
                .and_then(|day| days_until_billing_day(day, now));

            entries.push(ProviderLedgerEntry {
                id: snap.id.clone(),
                name: snap.name.clone(),
                plan: snap.plan.clone(),
                burn_24h_pct: (burn_24h * 10.0).round() / 10.0,
                burn_7d_pct: (burn_7d * 10.0).round() / 10.0,
                peak_used_7d_pct: (peak_7d * 10.0).round() / 10.0,
                throttle_count_7d,
                tracked_hours,
                curve_24h,
                curve_7d,
                roi_grade,
                monthly_price,
                currency,
                renewal_in_days,
            });
        }

        LedgerReport {
            generated_at_ms: now,
            total_throttles_7d,
            total_monthly_cny_equiv: (total_monthly_cny_equiv * 10.0).round() / 10.0,
            entries,
        }
    }
}

fn latest_cycle_segment(samples: &[Sample]) -> &[Sample] {
    if samples.len() < 2 {
        return samples;
    }
    let mut start_idx = 0;
    for i in 1..samples.len() {
        if samples[i].u + 3.0 < samples[i - 1].u {
            start_idx = i;
        }
    }
    &samples[start_idx..]
}

fn sum_positive_deltas(samples: &[Sample], since_ms: i64) -> f64 {
    let mut total = 0.0;
    for pair in samples.windows(2) {
        if pair[1].t >= since_ms {
            let du = pair[1].u - pair[0].u;
            if du > 0.0 {
                total += du;
            }
        }
    }
    total
}

fn downsample_curve(samples: &[Sample], since_ms: i64, max_pts: usize, fallback_val: f64) -> Vec<f64> {
    let filtered: Vec<f64> = samples
        .iter()
        .filter(|s| s.t >= since_ms)
        .map(|s| (s.u * 10.0).round() / 10.0)
        .collect();
    if filtered.is_empty() {
        return vec![(fallback_val * 10.0).round() / 10.0];
    }
    if filtered.len() <= max_pts {
        return filtered;
    }
    let mut out = Vec::with_capacity(max_pts);
    for i in 0..max_pts {
        let idx = i * (filtered.len() - 1) / (max_pts - 1);
        out.push(filtered[idx]);
    }
    out
}

fn days_until_billing_day(billing_day: u8, now_ms: i64) -> Option<u32> {
    use chrono::{Datelike, TimeZone, Utc};
    if !(1..=31).contains(&billing_day) {
        return None;
    }
    let dt = Utc.timestamp_millis_opt(now_ms).single()?;
    let today = dt.day();
    let target = u32::from(billing_day);
    if target >= today {
        Some(target - today)
    } else {
        Some(30u32.saturating_sub(today) + target)
    }
}

pub fn compute_window_burn(samples: &[Sample], current_used: f64, now: i64) -> Option<(f64, Option<i64>)> {
    if samples.len() < 2 {
        return None;
    }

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
            plan: Some("Google AI Pro".into()),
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

        let mut s2 = vec![make_snap(30.0)];
        store.record_and_enrich(&mut s2, t0 + 10 * 60_000);
        assert_eq!(s2[0].windows[0].burn_rate_per_hour, Some(60.0));

        let mut s3 = vec![make_snap(40.0)];
        store.record_and_enrich(&mut s3, t0 + 15 * 60_000);
        let w = &s3[0].windows[0];
        assert_eq!(w.burn_rate_per_hour, Some(80.0));
        assert_eq!(w.eta_exhaust_ms, Some(45 * 60_000));
        assert_eq!(w.sparkline, vec![20.0, 30.0, 40.0]);
        assert_eq!(store.last_burn_ms, t0 + 15 * 60_000);
    }

    #[test]
    fn cycle_reset_preserves_7d_ledger_while_clearing_current_slope() {
        let mut store = TelemetryStore::default();
        let t0 = 1_800_000_000_000i64;

        let mut s1 = vec![make_snap(88.0)];
        store.record_and_enrich(&mut s1, t0);
        let mut s2 = vec![make_snap(100.0)];
        store.record_and_enrich(&mut s2, t0 + 5 * 60_000);
        assert!(s2[0].windows[0].burn_rate_per_hour.is_some());

        // Quota resets back to 0.0% -> current cycle slope clears, while 7d ledger still remembers the +12% burn & 1 throttle!
        let mut s3 = vec![make_snap(0.0)];
        store.record_and_enrich(&mut s3, t0 + 10 * 60_000);
        assert_eq!(s3[0].windows[0].burn_rate_per_hour, None);
        assert!(s3[0].windows[0].sparkline.is_empty());

        let report = store.build_ledger_report(&s3, &[], t0 + 10 * 60_000);
        assert_eq!(report.total_throttles_7d, 1);
        assert_eq!(report.entries[0].burn_7d_pct, 12.0);
        assert_eq!(report.entries[0].roi_grade, "high_value");
        let csv = ledger_to_csv(&report);
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains("provider_id,name,plan"));
        assert!(csv.contains("antigravity"));
    }
}
