use serde::{Deserialize, Serialize};

/// One metered quota window or balance bucket, e.g. "5h (Gemini)" or "DeepSeek 余额".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindow {
    pub id: String,
    pub label: String,
    /// 0.0..=100.0. `None` for pure monetary balances or gateway latency rows without a percentage cap.
    pub used_percent: Option<f64>,
    /// Unix epoch milliseconds when this window resets.
    pub resets_at: Option<i64>,
    /// Total duration of the rolling/fixed window in seconds (used to draw the Pace Tick marker).
    pub window_seconds: Option<i64>,
    /// Concise secondary text, e.g. "剩余 195 / 300", "¥86.40", "18ms · 12 模型".
    pub detail: Option<String>,
}

impl QuotaWindow {
    pub fn percent(id: &str, label: &str, used: f64) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            used_percent: Some(clamp_percent(used)),
            resets_at: None,
            window_seconds: None,
            detail: None,
        }
    }

    pub fn balance(id: &str, label: &str, detail: impl Into<String>) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            used_percent: None,
            resets_at: None,
            window_seconds: None,
            detail: Some(detail.into()),
        }
    }

    pub fn resets(mut self, at_ms: Option<i64>) -> Self {
        self.resets_at = at_ms.filter(|&t| t > 0);
        self
    }

    pub fn window(mut self, seconds: Option<i64>) -> Self {
        self.window_seconds = seconds.filter(|&s| s > 0);
        self
    }

    pub fn with_detail(mut self, detail: Option<String>) -> Self {
        self.detail = detail.filter(|d| !d.trim().is_empty());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProviderStatus {
    Ok,
    NotConfigured { hint: String },
    Error { message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSnapshot {
    pub id: String,
    pub name: String,
    /// "ide" | "cli" | "codingPlan" | "balance" | "gateway"
    pub category: String,
    pub plan: Option<String>,
    pub source: String,
    pub status: ProviderStatus,
    pub windows: Vec<QuotaWindow>,
    pub fetched_at: i64,
    /// True when serving a cached snapshot because the upstream was temporarily unreachable or rate-limited.
    #[serde(default)]
    pub stale: bool,
    #[serde(default)]
    pub stale_reason: Option<String>,
}

#[derive(Debug)]
pub enum FetchError {
    NotConfigured(String),
    RateLimited { retry_after_secs: u64, message: String },
    Failed(String),
}

impl From<reqwest::Error> for FetchError {
    fn from(e: reqwest::Error) -> Self {
        let raw = if e.is_timeout() {
            "请求超时（网络波动或上游响应过慢）".to_string()
        } else if e.is_connect() {
            "无法连接上游服务（请检查网络或本地网关是否在线）".to_string()
        } else {
            format!("网络请求异常: {e}")
        };
        FetchError::Failed(redact_secrets(&raw))
    }
}

impl From<std::io::Error> for FetchError {
    fn from(e: std::io::Error) -> Self {
        FetchError::Failed(redact_secrets(&format!("读取本地文件失败: {e}")))
    }
}

impl From<serde_json::Error> for FetchError {
    fn from(e: serde_json::Error) -> Self {
        FetchError::Failed(redact_secrets(&format!("数据解析失败: {e}")))
    }
}

pub struct Fetched {
    pub plan: Option<String>,
    pub source: String,
    pub windows: Vec<QuotaWindow>,
}

/// Invariant I1: percentage is strictly bounded in `[0.0, 100.0]` and never NaN/Inf.
pub fn clamp_percent(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    v.clamp(0.0, 100.0)
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Invariant I5: scrubs credential tokens (`sk-...`, JWTs `eyJ...`, `Bearer ...`, session cookies) from messages.
pub fn redact_secrets(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for token in input.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        let clean = token.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ';' | '(' | ')' | '[' | ']'));
        let lower = clean.to_ascii_lowercase();
        let is_secret = clean.starts_with("sk-")
            || clean.starts_with("eyJ") && clean.matches('.').count() >= 2
            || clean.starts_with("gho_")
            || clean.starts_with("ghu_")
            || clean.starts_with("ghp_")
            || clean.starts_with("freellmapi-")
            || lower.contains("workoscursorsessiontoken=")
            || lower.starts_with("access_token=")
            || lower.starts_with("refresh_token=");
        if is_secret {
            out.push_str("[REDACTED]");
        } else {
            out.push_str(token);
        }
    }
    out
}

pub fn make_snapshot(
    id: &str,
    name: &str,
    category: &str,
    result: Result<Fetched, FetchError>,
) -> ProviderSnapshot {
    let fetched_at = now_ms();
    match result {
        Ok(f) => ProviderSnapshot {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            plan: f.plan.filter(|p| !p.trim().is_empty()),
            source: redact_secrets(&f.source),
            status: ProviderStatus::Ok,
            windows: f.windows,
            fetched_at,
            stale: false,
            stale_reason: None,
        },
        Err(FetchError::NotConfigured(hint)) => ProviderSnapshot {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            plan: None,
            source: String::new(),
            status: ProviderStatus::NotConfigured { hint: redact_secrets(&hint) },
            windows: vec![],
            fetched_at,
            stale: false,
            stale_reason: None,
        },
        Err(FetchError::RateLimited { message, .. }) | Err(FetchError::Failed(message)) => ProviderSnapshot {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            plan: None,
            source: String::new(),
            status: ProviderStatus::Error { message: redact_secrets(&message) },
            windows: vec![],
            fetched_at,
            stale: false,
            stale_reason: None,
        },
    }
}

pub fn parse_rfc3339_ms(s: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(s.trim())
        .ok()
        .map(|d| d.timestamp_millis())
}

pub fn epoch_to_ms(v: i64) -> i64 {
    if v <= 0 {
        0
    } else if v > 100_000_000_000 {
        v
    } else {
        v.saturating_mul(1000)
    }
}

pub fn fmt_money(symbol: &str, v: f64) -> String {
    if !v.is_finite() {
        return format!("{symbol}0.00");
    }
    format!("{symbol}{v:.2}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn clamp_always_finite_and_bounded(v in proptest::num::f64::ANY) {
            let c = clamp_percent(v);
            prop_assert!(c.is_finite());
            prop_assert!((0.0..=100.0).contains(&c));
        }

        #[test]
        fn epoch_normalisation_is_idempotent(secs in 1_000_000_000i64..4_000_000_000i64) {
            let ms = epoch_to_ms(secs);
            prop_assert_eq!(ms, secs * 1000);
            prop_assert_eq!(epoch_to_ms(ms), ms);
        }

        #[test]
        fn redact_never_leaks_sk_or_jwt(
            prefix in "[a-zA-Z0-9_]{0,12}",
            secret in "[a-zA-Z0-9_-]{16,40}",
            suffix in "[a-zA-Z0-9_]{0,12}"
        ) {
            let msg = format!("{prefix} sk-{secret} eyJhbGci.{secret}.sig ghp_{secret} {suffix}");
            let scrubbed = redact_secrets(&msg);
            let sk = format!("sk-{secret}");
            let jwt = format!("eyJhbGci.{secret}");
            let ghp = format!("ghp_{secret}");
            prop_assert!(!scrubbed.contains(&sk));
            prop_assert!(!scrubbed.contains(&jwt));
            prop_assert!(!scrubbed.contains(&ghp));
        }
    }

    #[test]
    fn rfc3339_parses_offsets() {
        assert_eq!(
            parse_rfc3339_ms("2026-01-01T00:00:00Z"),
            parse_rfc3339_ms("2026-01-01T08:00:00+08:00")
        );
        assert!(parse_rfc3339_ms("nope").is_none());
    }
}
