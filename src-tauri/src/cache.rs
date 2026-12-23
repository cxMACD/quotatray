//! Bounded snapshot cache & per-provider exponential backoff (7x24h stability engine).
//!
//! Guarantees:
//! - Instant 0ms startup from last valid disk snapshot (`snapshots-cache.json`).
//! - Stale-While-Revalidate (Invariant I3): transient network drops, PC sleep/wake socket resets,
//!   or HTTP 429 rate-limits preserve the last healthy quota reading (marked `stale: true`)
//!   rather than wiping cards blank or resetting to 0%.
//! - Bounded memory: caches at most `MAX_CACHED_PROVIDERS` entries, never grows unboundedly.

use crate::config::{app_home_dir, atomic_write};
use crate::model::{now_ms, ProviderSnapshot, ProviderStatus};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MAX_CACHED_PROVIDERS: usize = 48;
/// Do not serve stale cache older than 24 hours.
const MAX_STALE_AGE_MS: i64 = 24 * 3600 * 1000;

#[derive(Debug, Clone, Default)]
struct BackoffEntry {
    failures: u32,
    next_allowed_ms: i64,
    rate_limited_until_ms: i64,
}

#[derive(Default)]
pub struct StabilityCache {
    healthy: HashMap<String, ProviderSnapshot>,
    backoff: HashMap<String, BackoffEntry>,
}

pub fn cache_path() -> PathBuf {
    app_home_dir().join("snapshots-cache.json")
}

impl StabilityCache {
    pub fn load_from_disk() -> Self {
        Self::load_from(&cache_path())
    }

    pub fn load_from(path: &Path) -> Self {
        let mut me = Self::default();
        if let Ok(text) = std::fs::read_to_string(path)
            && let Ok(list) = serde_json::from_str::<Vec<ProviderSnapshot>>(&text)
        {
            let now = now_ms();
            for mut s in list.into_iter().take(MAX_CACHED_PROVIDERS) {
                if s.status == ProviderStatus::Ok
                    && now - s.fetched_at <= MAX_STALE_AGE_MS
                    && !s.source.contains("天前")
                {
                    s.stale = true;
                    me.healthy.insert(s.id.clone(), s);
                }
            }
        }
        me
    }

    pub fn initial_snapshots(&self) -> Vec<ProviderSnapshot> {
        let mut v: Vec<_> = self.healthy.values().cloned().collect();
        v.sort_by(|a, b| a.id.cmp(&b.id));
        v
    }

    pub fn evict(&mut self, id: &str) {
        self.healthy.remove(id);
        self.backoff.remove(id);
    }

    pub fn update_healthy_direct(&mut self, mut snap: ProviderSnapshot) {
        if snap.status == ProviderStatus::Ok {
            self.backoff.remove(&snap.id);
            snap.stale = false;
            snap.stale_reason = None;
            if self.healthy.len() < MAX_CACHED_PROVIDERS || self.healthy.contains_key(&snap.id) {
                self.healthy.insert(snap.id.clone(), snap);
            }
        }
    }

    /// Returns `Some(cached)` if the provider is currently in rate-limit / backoff cooldown and
    /// should NOT hit the network on this tick.
    pub fn check_cooldown(&self, id: &str, force_manual: bool, now: i64) -> Option<ProviderSnapshot> {
        let entry = self.backoff.get(id)?;
        // Explicit HTTP 429 rate-limit is always respected even on manual refresh to protect user's account.
        let blocked_until = if force_manual {
            entry.rate_limited_until_ms
        } else {
            entry.next_allowed_ms.max(entry.rate_limited_until_ms)
        };
        if now < blocked_until
            && let Some(mut prev) = self.healthy.get(id).cloned()
        {
            let wait_sec = ((blocked_until - now) / 1000).max(1);
            prev.stale = true;
            prev.stale_reason = Some(format!("冷却保护中（{wait_sec}s 后重试）"));
            return Some(prev);
        }
        None
    }

    /// Records the outcome of a provider fetch and applies Stale-While-Revalidate fallback.
    pub fn reconcile(
        &mut self,
        fresh: ProviderSnapshot,
        rate_limit_secs: Option<u64>,
        now: i64,
    ) -> ProviderSnapshot {
        match &fresh.status {
            ProviderStatus::Ok => {
                self.backoff.remove(&fresh.id);
                if self.healthy.len() >= MAX_CACHED_PROVIDERS
                    && !self.healthy.contains_key(&fresh.id)
                    && let Some(oldest_key) = self
                        .healthy
                        .iter()
                        .min_by_key(|(_, v)| v.fetched_at)
                        .map(|(k, _)| k.clone())
                {
                    self.healthy.remove(&oldest_key);
                }
                let mut clean = fresh;
                clean.stale = false;
                clean.stale_reason = None;
                self.healthy.insert(clean.id.clone(), clean.clone());
                clean
            }
            ProviderStatus::NotConfigured { .. } => {
                self.backoff.remove(&fresh.id);
                self.healthy.remove(&fresh.id);
                fresh
            }
            ProviderStatus::Error { message } => {
                // Explicit credential/cache expiration (`4A`) is authoritative truth — NEVER mask it with an old cached full bar!
                if message.contains("已过期") || message.contains("登录凭证已过期") {
                    self.healthy.remove(&fresh.id);
                    self.backoff.remove(&fresh.id);
                    return fresh;
                }

                let entry = self.backoff.entry(fresh.id.clone()).or_default();
                entry.failures = entry.failures.saturating_add(1);
                if let Some(secs) = rate_limit_secs {
                    let clamped = secs.clamp(15, 1800) as i64 * 1000;
                    entry.rate_limited_until_ms = now + clamped;
                    entry.next_allowed_ms = entry.rate_limited_until_ms;
                } else {
                    // Exponential backoff: 20s, 45s, 90s, 180s, capped at 300s (5m).
                    let delay_sec = match entry.failures {
                        1 => 20,
                        2 => 45,
                        3 => 90,
                        4 => 180,
                        _ => 300,
                    };
                    entry.next_allowed_ms = now + delay_sec * 1000;
                }

                // Stale-While-Revalidate fallback if we have a recent (<24h) good reading.
                if let Some(prev) = self.healthy.get(&fresh.id)
                    && now - prev.fetched_at <= MAX_STALE_AGE_MS
                {
                    let mut fallback = prev.clone();
                    fallback.stale = true;
                    fallback.stale_reason = Some(message.clone());
                    return fallback;
                }
                fresh
            }
        }
    }

    pub fn persist_to_disk(&self) {
        self.persist_to(&cache_path());
    }

    pub fn persist_to(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let list: Vec<&ProviderSnapshot> = self.healthy.values().collect();
        if let Ok(json) = serde_json::to_string(&list) {
            let _ = atomic_write(path, &json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::QuotaWindow;
    use proptest::prelude::*;

    fn ok_snap(id: &str, pct: f64, at: i64) -> ProviderSnapshot {
        ProviderSnapshot {
            id: id.into(),
            name: id.into(),
            category: "ide".into(),
            plan: Some("Pro".into()),
            source: "test".into(),
            status: ProviderStatus::Ok,
            windows: vec![QuotaWindow::percent("5h", "5h", pct)],
            fetched_at: at,
            stale: false,
            stale_reason: None,
        }
    }

    fn err_snap(id: &str, msg: &str, at: i64) -> ProviderSnapshot {
        ProviderSnapshot {
            id: id.into(),
            name: id.into(),
            category: "ide".into(),
            plan: None,
            source: String::new(),
            status: ProviderStatus::Error { message: msg.into() },
            windows: vec![],
            fetched_at: at,
            stale: false,
            stale_reason: None,
        }
    }

    #[test]
    fn stale_fallback_preserves_last_good_reading_and_recovers() {
        let mut c = StabilityCache::default();
        let t0 = 1_800_000_000_000i64;
        let s1 = c.reconcile(ok_snap("claude", 42.0, t0), None, t0);
        assert!(!s1.stale);

        // Network drops 2 minutes later -> preserves 42.0% with stale=true!
        let s2 = c.reconcile(err_snap("claude", "timeout", t0 + 120_000), None, t0 + 120_000);
        assert_eq!(s2.status, ProviderStatus::Ok);
        assert!(s2.stale);
        assert_eq!(s2.windows[0].used_percent, Some(42.0));
        assert_eq!(s2.stale_reason.as_deref(), Some("timeout"));

        // Network recovers -> stale clears!
        let s3 = c.reconcile(ok_snap("claude", 45.0, t0 + 240_000), None, t0 + 240_000);
        assert!(!s3.stale);
        assert_eq!(s3.windows[0].used_percent, Some(45.0));
        assert!(c.check_cooldown("claude", false, t0 + 241_000).is_none());
    }

    proptest! {
        /// Invariant: cache map size never exceeds MAX_CACHED_PROVIDERS regardless of unique provider IDs.
        #[test]
        fn cache_size_is_strictly_bounded(count in 1usize..120) {
            let mut c = StabilityCache::default();
            for i in 0..count {
                c.reconcile(ok_snap(&format!("p-{i}"), 50.0, i as i64 * 1000 + 1000), None, 200_000);
            }
            prop_assert!(c.healthy.len() <= MAX_CACHED_PROVIDERS);
        }
    }
}
