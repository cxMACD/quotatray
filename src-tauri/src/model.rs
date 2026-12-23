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
    /// Real-time short-term consumption slope in `%/hour` computed from local telemetry ring buffer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burn_rate_per_hour: Option<f64>,
    /// Estimated milliseconds until 100% exhaustion at `burn_rate_per_hour`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eta_exhaust_ms: Option<i64>,
    /// Recent usage percentage history points (`0.0..=100.0`) for rendering an inline trend sparkline.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sparkline: Vec<f64>,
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
            burn_rate_per_hour: None,
            eta_exhaust_ms: None,
            sparkline: Vec::new(),
        }
    }

    /// Invariant I6: For rolling quota windows read from local disk snapshots, if `resets_at <= now_ms`,
    /// the quota cycle has already rolled over to 0% used (100% remaining).
    pub fn percent_expiring(
        id: &str,
        label: &str,
        used: f64,
        resets_at: Option<i64>,
        now_ms: i64,
    ) -> Self {
        if resets_at.is_some_and(|r| r > 0 && r <= now_ms) {
            Self::percent(id, label, 0.0)
        } else {
            Self::percent(id, label, used).resets(resets_at.filter(|&r| r > now_ms))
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
            burn_rate_per_hour: None,
            eta_exhaust_ms: None,
            sparkline: Vec::new(),
        }
    }

    /// Credits / Points bucket: displays ONLY remaining credits/points without a 0..100% progress bar.
    pub fn credits(id: &str, label: &str, remaining_text: impl Into<String>) -> Self {
        Self::balance(id, label, remaining_text)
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

#[derive(Debug, Clone)]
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

/// Invariant I5: Context- & substring-aware credential scrubber.
/// Redacts `sk-*`, GitHub PATs (`ghp_*`/`gho_*`/`ghu_*`/`ghs_*`/`github_pat_*`), `GOCSPX-*`,
/// `freellmapi-*`, JWTs (`eyJ*.*.*`), `Bearer <tok>`, `Cloud-IDE-JWT <tok>`, and key-value secrets
/// (`apiKey`, `api_key`, `access_token`, `refresh_token`, `client_secret`, `WorkosCursorSessionToken`, `token`)
/// even when embedded inside JSON bodies, URL query parameters, or HTTP headers.
pub fn redact_secrets(input: &str) -> String {
    const PREFIXES: &[&str] = &[
        "sk-",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "github_pat_",
        "freellmapi-",
        "GOCSPX-",
        "xoxb-",
        "xoxp-",
    ];
    const KV_KEYS: &[&str] = &[
        "workoscursorsessiontoken",
        "client_secret",
        "clientsecret",
        "refresh_token",
        "refreshtoken",
        "access_token",
        "accesstoken",
        "auth_token",
        "authtoken",
        "api_key",
        "apikey",
        "secret",
        "token",
    ];
    const AUTH_SCHEMES: &[&str] = &["bearer ", "cloud-ide-jwt "];

    fn is_tok_char(b: u8) -> bool {
        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'%')
    }

    let bytes = input.as_bytes();
    let len = bytes.len();
    let lower = input.to_ascii_lowercase();
    let lbytes = lower.as_bytes();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        // 1. Auth schemes: `Bearer <secret>` or `Cloud-IDE-JWT <secret>`
        let mut matched_scheme = None;
        for scheme in AUTH_SCHEMES {
            if lower[i..].starts_with(scheme) {
                let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
                if prev_ok {
                    matched_scheme = Some(scheme.len());
                    break;
                }
            }
        }
        if let Some(slen) = matched_scheme {
            out.push_str(&input[i..i + slen]);
            i += slen;
            while i < len && bytes[i] == b' ' {
                out.push(' ');
                i += 1;
            }
            let start = i;
            while i < len && is_tok_char(bytes[i]) {
                i += 1;
            }
            if i > start {
                out.push_str("[REDACTED]");
            }
            continue;
        }

        // 2. Known token prefixes anywhere in string (`sk-...`, `ghp_...`, `github_pat_...`)
        let mut matched_prefix = false;
        for pref in PREFIXES {
            if input[i..].starts_with(pref) {
                let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
                if prev_ok {
                    let mut end = i + pref.len();
                    while end < len && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'_' | b'-')) {
                        end += 1;
                    }
                    if end - i >= pref.len() + 4 {
                        out.push_str("[REDACTED]");
                        i = end;
                        matched_prefix = true;
                        break;
                    }
                }
            }
        }
        if matched_prefix {
            continue;
        }

        // 3. JWT pattern `eyJ<base64url>.<base64url>.<sig>` anywhere in string
        if input[i..].starts_with("eyJ") && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let mut end = i;
            let mut dots = 0;
            while end < len && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'_' | b'-' | b'.')) {
                if bytes[end] == b'.' {
                    dots += 1;
                }
                end += 1;
            }
            if dots >= 2 && end - i >= 14 {
                out.push_str("[REDACTED]");
                i = end;
                continue;
            }
        }

        // 4. Key-value secrets in URL query (`api_key=xxx`) or JSON (`"apiKey": "xxx"`)
        let mut matched_kv = false;
        for key in KV_KEYS {
            if lbytes[i..].starts_with(key.as_bytes()) {
                let prev_ok = i == 0 || !lbytes[i - 1].is_ascii_alphanumeric();
                let mut p = i + key.len();
                if !prev_ok || (p < len && lbytes[p].is_ascii_alphanumeric()) {
                    continue;
                }
                // Optional closing quote + whitespace + `=` or `:` + whitespace + optional opening quote
                let mut sep_end = p;
                if sep_end < len && matches!(bytes[sep_end], b'"' | b'\'') {
                    sep_end += 1;
                }
                while sep_end < len && bytes[sep_end] == b' ' {
                    sep_end += 1;
                }
                if sep_end < len && matches!(bytes[sep_end], b'=' | b':') {
                    sep_end += 1;
                    while sep_end < len && bytes[sep_end] == b' ' {
                        sep_end += 1;
                    }
                    let quote = if sep_end < len && matches!(bytes[sep_end], b'"' | b'\'') {
                        let q = bytes[sep_end];
                        sep_end += 1;
                        Some(q)
                    } else {
                        None
                    };
                    let val_start = sep_end;
                    if let Some(q) = quote {
                        while sep_end < len && bytes[sep_end] != q {
                            sep_end += 1;
                        }
                    } else {
                        while sep_end < len
                            && !matches!(
                                bytes[sep_end],
                                b'&' | b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b',' | b';' | b'}' | b')'
                            )
                        {
                            sep_end += 1;
                        }
                    }
                    if sep_end > val_start {
                        out.push_str(&input[i..val_start]);
                        out.push_str("[REDACTED]");
                        i = sep_end;
                        matched_kv = true;
                        break;
                    }
                }
                let _ = &mut p;
            }
        }
        if matched_kv {
            continue;
        }

        // Advance by one full UTF-8 character safely (never slice mid-codepoint!)
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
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
        fn redact_never_leaks_sk_or_jwt_in_any_context(
            prefix in "[a-zA-Z0-9_\u{4e00}-\u{9fa5}]{0,12}",
            secret in "[a-zA-Z0-9_-]{16,40}",
            suffix in "[a-zA-Z0-9_\u{4e00}-\u{9fa5}]{0,12}"
        ) {
            let msg = format!(
                "{prefix} {{\"apiKey\":\"sk-{secret}\"}} ?access_token={secret}&g=ghp_{secret} Authorization: Bearer {secret} jwt=eyJhbGci.{secret}.sig {suffix}"
            );
            let scrubbed = redact_secrets(&msg);
            prop_assert!(!scrubbed.contains(&secret), "Leaked secret in: {scrubbed}");
        }

        #[test]
        fn expired_rolling_windows_always_decay_to_zero(
            used in 0.1f64..100.0,
            now in 1_800_000_000_000i64..2_000_000_000_000i64,
            past_delta in 0i64..86_400_000i64,
            future_delta in 1i64..86_400_000i64,
        ) {
            let expired = QuotaWindow::percent_expiring("5h", "5h", used, Some(now - past_delta), now);
            prop_assert_eq!(expired.used_percent, Some(0.0));
            prop_assert_eq!(expired.resets_at, None);

            let active = QuotaWindow::percent_expiring("5h", "5h", used, Some(now + future_delta), now);
            prop_assert!((active.used_percent.unwrap() - used).abs() < 1e-9);
            prop_assert_eq!(active.resets_at, Some(now + future_delta));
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

    #[test]
    fn redacts_embedded_json_url_and_bearer_secrets() {
        let json_leak = r#"upstream 401: {"apiKey":"sk-proj-1234567890abcdef"}"#;
        let url_leak = "GET https://relay.example.com/v1/usage?api_key=sk-9876543210fedcba&x=1 failed";
        let bearer_leak = "header Authorization: Bearer pat_secret_token_99887766 rejected";
        let gh_leak = "token=github_pat_11AABB_secret9988776655";

        for sample in [json_leak, url_leak, bearer_leak, gh_leak] {
            let clean = redact_secrets(sample);
            assert!(
                !clean.contains("1234567890")
                    && !clean.contains("9876543210")
                    && !clean.contains("99887766"),
                "Secret leaked in: {clean}"
            );
        }
    }
}
