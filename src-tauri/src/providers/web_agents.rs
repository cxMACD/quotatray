//! Web-session & Always-On AI Agent quota extractors:
//! - **ChatGPT Web & OpenAI `dots`** (`chatgpt-web` -> `https://chatgpt.com/#settings/usage`)
//! - **xAI Grok & `Grok Bot`** (`grok-web` -> `https://grok.com/`)
//! - **Meta `Muse`** (`muse-web` -> `https://muse.ai/`)
//!
//! Architecture:
//! - Uses Tauri's first-party persistent WebView2 / WKWebView profile so users sign in normally in
//!   a visible official window (zero cookie-DB decryption hacks, zero Cloudflare TLS blocks, zero
//!   anti-bot bypasses).
//! - A read-only same-origin probe script extracts structured cycle percentages, reset timestamps,
//!   and remaining credits, delivering JSON back to Rust via `.on_document_title_changed("__QT_QUOTA__:")`
//!   so external websites NEVER receive `__TAURI_INTERNALS__` IPC privileges.

use super::{as_f64, as_i64, codex, coding_plans, read_json, Ctx};
use crate::config::{app_home_dir, atomic_write};
use crate::model::{epoch_to_ms, now_ms, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StoredWebQuota {
    pub plan: Option<String>,
    pub source: String,
    pub saved_at_ms: i64,
    pub windows: Vec<QuotaWindow>,
}

pub fn web_quotas_path() -> PathBuf {
    app_home_dir().join("web-quotas.json")
}

pub fn load_all_stored() -> HashMap<String, StoredWebQuota> {
    let p = web_quotas_path();
    let Ok(text) = std::fs::read_to_string(p) else {
        return HashMap::new();
    };
    serde_json::from_str::<HashMap<String, StoredWebQuota>>(text.trim_start_matches('\u{feff}'))
        .unwrap_or_default()
}

pub fn save_stored_entry(provider_id: &str, entry: StoredWebQuota) -> Result<(), String> {
    let mut all = load_all_stored();
    all.insert(provider_id.to_string(), entry);
    let path = web_quotas_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let json = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    atomic_write(&path, &(json + "\n"))
}

pub fn login_url_for(provider_id: &str) -> Option<(&'static str, &'static str)> {
    match provider_id {
        "chatgpt-web" => Some(("ChatGPT & Dots 用量页", "https://chatgpt.com/settings/usage?tab=overview")),
        "grok-web" => Some(("Grok / Grok Bot", "https://grok.com/")),
        "muse-web" => Some(("Meta Muse", "https://muse.ai/")),
        "aliyun-coding" => Some((
            "阿里云百炼 Token/Coding Plan 订阅页",
            "https://bailian.console.aliyun.com/cn-beijing/subscription/token-plan",
        )),
        "volcengine-coding" => Some((
            "火山方舟 Coding Plan 订阅页",
            "https://console.volcengine.com/ark/region:cn-beijing/subscription/coding-plan",
        )),
        _ => None,
    }
}

#[cfg(windows)]
pub fn headless_probe_url_for(provider_id: &str) -> Option<(&'static str, &'static str)> {
    match provider_id {
        "chatgpt-web" => Some(("ChatGPT", "https://chatgpt.com/")),
        other => login_url_for(other),
    }
}

pub async fn fetch_chatgpt_web(ctx: &Ctx) -> Result<Fetched, FetchError> {
    if let Some(f) = read_cached_web_provider("chatgpt-web", now_ms()) {
        return Ok(f);
    }
    if let Some(mut f) = codex::fetch_local_only(ctx) {
        f.source = "ChatGPT & Dots 本地会话共享池".into();
        return Ok(f);
    }
    Err(FetchError::NotConfigured(
        "点击「静默读取现有登录」直接后台读取 Turbo 浏览器已登录的 ChatGPT 额度（无需开新网页）".into(),
    ))
}

pub async fn fetch_grok_web() -> Result<Fetched, FetchError> {
    if let Some(f) = read_cached_web_provider("grok-web", now_ms()) {
        return Ok(f);
    }
    Err(FetchError::NotConfigured(
        "点击「静默读取现有登录」直接后台读取 Turbo 浏览器已登录的 Grok 额度（无需开新网页）".into(),
    ))
}

pub async fn fetch_muse_web() -> Result<Fetched, FetchError> {
    if let Some(f) = read_cached_web_provider("muse-web", now_ms()) {
        return Ok(f);
    }
    if let Some(home) = dirs::home_dir() {
        let local_muse = home.join(".muse").join("quota.json");
        if local_muse.exists()
            && let Ok(v) = read_json(&local_muse)
            && let Some(entry) = parse_incoming_web_payload("muse-web", &v, now_ms())
        {
            return Ok(Fetched {
                plan: entry.plan,
                source: entry.source,
                windows: entry.windows,
            });
        }
    }
    Err(FetchError::NotConfigured(
        "点击「静默读取现有登录」直接后台读取 Turbo 浏览器已登录的 Meta Muse 额度".into(),
    ))
}

pub fn read_cached_web_provider(provider_id: &str, now: i64) -> Option<Fetched> {
    let all = load_all_stored();
    let item = all.get(provider_id)?;
    if item.windows.is_empty() {
        return None;
    }
    let wins: Vec<QuotaWindow> = item
        .windows
        .iter()
        .cloned()
        .map(|mut w| {
            // Apply expired rolling window decay invariant automatically
            if let Some(r) = w.resets_at
                && r > 0
                && r <= now
                && w.used_percent.is_some()
            {
                w.used_percent = Some(0.0);
                w.resets_at = None;
            }
            w
        })
        .collect();

    let age_ms = (now - item.saved_at_ms).max(0);
    let source = format_web_cache_source(&item.source, age_ms);

    Some(Fetched {
        plan: item.plan.clone(),
        source,
        windows: wins,
    })
}

pub fn format_web_cache_source(base_source: &str, age_ms: i64) -> String {
    const DAY_MS: i64 = 86_400_000;
    if age_ms >= DAY_MS {
        let days = age_ms / DAY_MS;
        format!("{base_source} · 缓存于 {days}天前")
    } else {
        base_source.to_string()
    }
}

/// Parses the JSON emitted by the in-webview same-origin probe script into normalized `QuotaWindow`s.
/// Strictly follows user display law:
/// - Rolling time-reset pools (5h / 2h / weekly) -> `QuotaWindow::percent_expiring(...)`
/// - Credits / Points / Top-up tokens -> `QuotaWindow::credits(...)` (ONLY remaining points, NO % bar!)
pub fn parse_incoming_web_payload(
    provider_id: &str,
    body: &Value,
    now: i64,
) -> Option<StoredWebQuota> {
    match provider_id {
        "chatgpt-web" => parse_chatgpt_payload(body, now),
        "grok-web" => parse_grok_payload(body, now),
        "muse-web" => parse_muse_payload(body, now),
        "aliyun-coding" => {
            if let Some(dom) = body.get("domText").and_then(Value::as_str)
                && let Some(parsed) = parse_console_dom_text("aliyun-coding", dom, now)
            {
                return Some(parsed);
            }
            let api_parsed = coding_plans::parse_aliyun_coding(body, now);
            if !api_parsed.windows.is_empty() {
                return Some(StoredWebQuota {
                    plan: api_parsed.plan,
                    source: "阿里云百炼 (Turbo 现有凭证同步)".into(),
                    saved_at_ms: now,
                    windows: api_parsed.windows,
                });
            }
            parse_generic_web_windows(
                body,
                "百炼 Coding Plan",
                "阿里云百炼 (Turbo 现有凭证同步)",
                now,
            )
        }
        "volcengine-coding" => {
            if let Some(dom) = body.get("domText").and_then(Value::as_str)
                && let Some(parsed) = parse_console_dom_text("volcengine-coding", dom, now)
            {
                return Some(parsed);
            }
            let volc_parsed = coding_plans::parse_volcengine_seat_usages(body, None);
            if !volc_parsed.windows.is_empty() {
                return Some(StoredWebQuota {
                    plan: volc_parsed.plan,
                    source: "火山方舟 (Turbo 现有凭证同步)".into(),
                    saved_at_ms: now,
                    windows: volc_parsed.windows,
                });
            }
            let generic_api = coding_plans::parse_aliyun_coding(body, now);
            if !generic_api.windows.is_empty() {
                return Some(StoredWebQuota {
                    plan: Some("方舟 Coding Plan".into()),
                    source: "火山方舟 (Turbo 现有凭证同步)".into(),
                    saved_at_ms: now,
                    windows: generic_api.windows,
                });
            }
            parse_generic_web_windows(
                body,
                "方舟 Coding Plan",
                "火山方舟 (Turbo 现有凭证同步)",
                now,
            )
        }
        _ => None,
    }
}

/// Parses real multi-line rendered DOM text from Volcengine Ark Coding Plan (`近5小时用量\n即将重置\n0\n%`,
/// `近一周用量\n3天1小时后重置\n1.26\n%`) and Alibaba Cloud Bailian Token Plan / Coding Plan.
pub fn parse_console_dom_text(provider_id: &str, text: &str, now: i64) -> Option<StoredWebQuota> {
    if text.contains("您当前处于未登录状态")
        || text.contains("您还未订阅 Token Plan")
        || text.contains("您还未订阅 Coding Plan")
    {
        return None;
    }

    let plan = if text.contains("Coding Plan Pro") {
        Some("Coding Plan Pro".into())
    } else if text.contains("Coding Plan Lite") {
        Some("Coding Plan Lite".into())
    } else if text.contains("Token Plan") && provider_id == "aliyun-coding" {
        Some("百炼 Token Plan".into())
    } else if provider_id == "volcengine-coding" {
        Some("方舟 Coding Plan".into())
    } else {
        Some("百炼 Coding Plan".into())
    };

    let specs: &[(&str, &str, i64, &[&str])] = &[
        (
            "5h",
            "5 小时窗口",
            5 * 3600,
            &["近5小时用量", "近 5 小时用量", "近5小时", "近 5 小时", "每5小时", "每 5 小时", "5小时窗口"],
        ),
        (
            "weekly",
            "每周限额",
            7 * 86400,
            &["近一周用量", "近 1 周用量", "每周限额", "每周用量", "本周用量", "周用量", "周额度"],
        ),
        (
            "monthly",
            "每月限额",
            30 * 86400,
            &["近一月用量", "近 1 月用量", "每月限额", "每月用量", "本月用量", "月用量", "月额度"],
        ),
    ];

    let mut windows = Vec::new();
    for (id, label, secs, keywords) in specs {
        let Some((pos, kw)) = keywords
            .iter()
            .filter_map(|k| text.find(k).map(|p| (p, *k)))
            .min_by_key(|(p, _)| *p)
        else {
            continue;
        };

        let raw_after: String = text[pos + kw.len()..].chars().take(160).collect();
        let boundary = [
            "近5小时", "近 5 小时", "每5小时", "近一周", "近 1 周", "每周", "本周",
            "近一月", "近 1 月", "每月", "本月", "开始使用", "使用指南",
        ]
        .iter()
        .filter_map(|b| raw_after.find(b).filter(|&i| i > 0))
        .min()
        .unwrap_or(raw_after.len());
        let after = &raw_after[..boundary];
        let (reset_ms, metric_slice) = extract_zh_reset_and_tail(after, now);

        if let Some((used, limit)) = extract_first_fraction(metric_slice) {
            let rem = (limit - used).max(0.0);
            windows.push(
                QuotaWindow::percent_expiring(id, label, (used / limit) * 100.0, reset_ms, now)
                    .window(Some(*secs))
                    .with_detail(Some(format!("剩余 {rem:.0} / {limit:.0}"))),
            );
        } else if let Some(pct) = extract_first_percentage(metric_slice) {
            windows.push(
                QuotaWindow::percent_expiring(id, label, pct, reset_ms, now).window(Some(*secs)),
            );
        }
    }

    if windows.is_empty() {
        return None;
    }

    let source = if provider_id == "volcengine-coding" {
        "火山方舟 (Turbo 现有登录静默同步)"
    } else {
        "阿里云百炼 (Turbo 现有登录静默同步)"
    };
    Some(StoredWebQuota {
        plan,
        source: source.into(),
        saved_at_ms: now,
        windows,
    })
}

fn extract_zh_reset_and_tail(s: &str, now: i64) -> (Option<i64>, &str) {
    if let Some(idx) = s.find("后重置") {
        let before = &s[..idx];
        let tail = &s[idx + "后重置".len()..];
        let days = number_before_unit(before, "天").unwrap_or(0);
        let hours = number_before_unit(before, "小时").unwrap_or(0);
        let mins = number_before_unit(before, "分钟")
            .or_else(|| number_before_unit(before, "分"))
            .unwrap_or(0);
        let total_secs = days * 86400 + hours * 3600 + mins * 60;
        let reset = (total_secs > 0).then_some(now + total_secs * 1000);
        return (reset, tail);
    }
    if let Some(idx) = s.find("即将重置") {
        let tail = &s[idx + "即将重置".len()..];
        return (Some(now + 120_000), tail);
    }
    (None, s)
}

fn number_before_unit(s: &str, unit: &str) -> Option<i64> {
    let idx = s.find(unit)?;
    let prefix = s[..idx].trim_end();
    let digits: String = prefix
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse::<i64>().ok()
}

fn extract_first_percentage(s: &str) -> Option<f64> {
    let pct_idx = s.find('%')?;
    let before = s[..pct_idx].trim_end();
    let num_str: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let val = num_str.parse::<f64>().ok()?;
    (0.0..=100.0).contains(&val).then_some(val)
}

fn extract_first_fraction(s: &str) -> Option<(f64, f64)> {
    let slash = s.find('/')?;
    let pct_pos = s.find('%').unwrap_or(usize::MAX);
    if slash > pct_pos {
        return None;
    }
    let left = s[..slash].trim_end();
    let right = s[slash + 1..].trim_start();
    let a_str: String = left
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .filter(|c| *c != ',')
        .collect();
    let b_str: String = right
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
        .filter(|c| *c != ',')
        .collect();
    let a = a_str.parse::<f64>().ok()?;
    let b = b_str.parse::<f64>().ok()?;
    if b <= 0.0 || a > b * 1.05 || (2024.0..=2035.0).contains(&a) && b <= 12.0 {
        return None;
    }
    Some((a, b))
}

fn parse_chatgpt_payload(body: &Value, now: i64) -> Option<StoredWebQuota> {
    // 1. Standard `/backend-api/wham/usage` shape
    if body.get("rate_limit").is_some() {
        let mut f = codex::parse_api(body);
        // Ensure Credits row uses pure credits format (remaining balance only, no % bar)
        for w in &mut f.windows {
            if w.id == "credits" {
                w.used_percent = None;
                w.label = "剩余积分".into();
            } else if w.id == "secondary" {
                w.label = "每周额度 (ChatGPT & Dots)".into();
            }
        }
        if !f.windows.is_empty() {
            return Some(StoredWebQuota {
                plan: f.plan.or_else(|| Some("ChatGPT Web".into())),
                source: "chatgpt.com 网页实时会话".into(),
                saved_at_ms: now,
                windows: f.windows,
            });
        }
    }

    // 2. Normalized `{ plan, windows: [...], credits }` shape from DOM / fallback probe
    parse_generic_web_windows(body, "ChatGPT & Dots", "chatgpt.com 网页会话", now)
}

fn parse_grok_payload(body: &Value, now: i64) -> Option<StoredWebQuota> {
    let mut windows = Vec::new();
    let mut plan = body["plan"]
        .as_str()
        .or_else(|| body["tier"].as_str())
        .map(str::to_string);

    // 1. Weekly shared usage pool (Grok / SuperGrok / Grok Bot 2026 unified pool)
    if let Some(wk_pct) = body
        .get("weeklyUsedPercent")
        .or_else(|| body.pointer("/weeklyPool/usedPercent"))
        .and_then(as_f64)
    {
        let reset = body
            .get("weeklyResetsAt")
            .or_else(|| body.pointer("/weeklyPool/resetsAt"))
            .and_then(parse_any_ts_ms);
        windows.push(
            QuotaWindow::percent_expiring("weekly", "每周共享池 (Grok & Bot)", wk_pct, reset, now)
                .window(Some(7 * 86400)),
        );
    }

    // 2. `/rest/rate-limits` buckets (`default`, `reasoning`, or root `{remainingQueries, totalQueries, windowSizeSeconds}`)
    for (ptr, id, label) in [
        ("/default", "default_win", "对话窗口 (Grok)"),
        ("/reasoning", "reasoning_win", "深度推理 / Grok Bot"),
        ("", "rate_win", "当前周期窗口"),
    ] {
        let node = if ptr.is_empty() {
            body
        } else {
            body.pointer(ptr).unwrap_or(&Value::Null)
        };
        if !ptr.is_empty() && node.is_null() {
            continue;
        }
        if ptr.is_empty() && !windows.is_empty() {
            continue;
        }
        if let (Some(rem), Some(tot)) = (
            node.get("remainingQueries").and_then(as_f64),
            node.get("totalQueries").and_then(as_f64),
        ) && tot > 0.0
        {
            let win_secs = node.get("windowSizeSeconds").and_then(as_i64).unwrap_or(7200);
            let wait_secs = node.get("waitTimeSeconds").and_then(as_i64).unwrap_or(0);
            let reset = if wait_secs > 0 {
                Some(now + wait_secs * 1000)
            } else {
                Some(now + win_secs * 1000)
            };
            let used_pct = ((tot - rem).max(0.0) / tot) * 100.0;
            let hrs = (win_secs as f64 / 3600.0).round().max(1.0) as i64;
            let full_label = if win_secs >= 6 * 86400 {
                format!("{label} (周限)")
            } else {
                format!("{label} ({hrs}h)")
            };
            windows.push(
                QuotaWindow::percent_expiring(id, &full_label, used_pct, reset, now)
                    .window(Some(win_secs))
                    .with_detail(Some(format!("余 {:.0}/{:.0}", rem.max(0.0), tot))),
            );
            if plan.is_none() {
                plan = Some(if tot >= 100.0 { "SuperGrok".into() } else { "Grok".into() });
            }
        }
    }

    // 3. Prepaid Extra Credits -> pure credits display (NO percentage bar!)
    if let Some(cred) = body
        .get("remainingCredits")
        .or_else(|| body.get("prepaidCredits"))
    {
        if let Some(n) = as_f64(cred)
            && n > 0.0
        {
            windows.push(QuotaWindow::credits("credits", "预付积分", format!("{n:.0} 积分")));
        } else if let Some(s) = cred.as_str().filter(|s| !s.trim().is_empty()) {
            windows.push(QuotaWindow::credits("credits", "预付积分", s.trim()));
        }
    }

    if windows.is_empty() {
        return parse_generic_web_windows(body, "Grok", "grok.com 网页会话", now);
    }

    Some(StoredWebQuota {
        plan: plan.or_else(|| Some("Grok".into())),
        source: "grok.com 网页实时会话".into(),
        saved_at_ms: now,
        windows,
    })
}

fn parse_muse_payload(body: &Value, now: i64) -> Option<StoredWebQuota> {
    let mut windows = Vec::new();
    let plan = body["plan"]
        .as_str()
        .or_else(|| body["tier"].as_str())
        .map(str::to_string);

    // 1. Weekly Token Allowance (`100M` Free / `500M` Power / `3B` Maximum) -> Weekly reset percentage bar!
    let wk_used_pct = body
        .get("weeklyUsedPercent")
        .and_then(as_f64)
        .or_else(|| {
            let u = body.get("weeklyTokensUsed").or_else(|| body.get("usedTokens")).and_then(as_f64)?;
            let t = body.get("weeklyTokensLimit").or_else(|| body.get("tokenLimit")).and_then(as_f64)?;
            (t > 0.0).then_some((u / t) * 100.0)
        })
        .or_else(|| {
            let rem = body.get("weeklyTokensRemaining").and_then(as_f64)?;
            let t = body.get("weeklyTokensLimit").or_else(|| body.get("tokenLimit")).and_then(as_f64)?;
            (t > 0.0).then_some(((t - rem).max(0.0) / t) * 100.0)
        });

    if let Some(pct) = wk_used_pct {
        let reset = body
            .get("weeklyResetsAt")
            .or_else(|| body.get("resetsAt"))
            .or_else(|| body.get("nextResetAt"))
            .and_then(parse_any_ts_ms);
        let detail = match (
            body.get("weeklyTokensRemaining").and_then(as_f64),
            body.get("weeklyTokensLimit").or_else(|| body.get("tokenLimit")).and_then(as_f64),
        ) {
            (Some(r), Some(t)) => Some(format!("余 {} / {}", fmt_compact_tokens(r), fmt_compact_tokens(t))),
            _ => None,
        };
        windows.push(
            QuotaWindow::percent_expiring("weekly_tokens", "每周 Token 额度", pct, reset, now)
                .window(Some(7 * 86400))
                .with_detail(detail),
        );
    }

    // 2. Non-expiring one-time top-up credits / bonus tokens -> pure credits display (NO % bar!)
    if let Some(bonus) = body
        .get("bonusTokens")
        .or_else(|| body.get("extraCredits"))
        .or_else(|| body.get("credits"))
    {
        if let Some(n) = as_f64(bonus)
            && n > 0.0
        {
            let txt = if n >= 100_000.0 {
                format!("{} 积分", fmt_compact_tokens(n))
            } else {
                format!("{n:.0} 积分")
            };
            windows.push(QuotaWindow::credits("extra_credits", "剩余积分包", txt));
        } else if let Some(s) = bonus.as_str().filter(|s| !s.trim().is_empty()) {
            windows.push(QuotaWindow::credits("extra_credits", "剩余积分包", s.trim()));
        }
    }

    if windows.is_empty() {
        return parse_generic_web_windows(body, "Meta Muse", "muse.ai 网页会话", now);
    }

    Some(StoredWebQuota {
        plan: plan.or_else(|| Some("Muse".into())),
        source: "muse.ai 网页实时会话".into(),
        saved_at_ms: now,
        windows,
    })
}

fn parse_generic_web_windows(
    body: &Value,
    default_plan: &str,
    source: &str,
    now: i64,
) -> Option<StoredWebQuota> {
    let mut windows = Vec::new();
    if let Some(arr) = body.get("windows").and_then(Value::as_array) {
        for (i, item) in arr.iter().enumerate() {
            let label = item["label"].as_str().unwrap_or("周期额度");
            let id = item["id"].as_str().map(str::to_string).unwrap_or_else(|| format!("w_{i}"));
            if let Some(credits_str) = item.get("creditsText").and_then(Value::as_str) {
                windows.push(QuotaWindow::credits(&id, label, credits_str));
            } else if let Some(pct) = item.get("usedPercent").and_then(as_f64) {
                let reset = item.get("resetsAt").and_then(parse_any_ts_ms);
                let win_secs = item.get("windowSeconds").and_then(as_i64);
                let detail = item.get("detail").and_then(Value::as_str).map(str::to_string);
                windows.push(
                    QuotaWindow::percent_expiring(&id, label, pct, reset, now)
                        .window(win_secs)
                        .with_detail(detail),
                );
            }
        }
    }
    if windows.is_empty() {
        return None;
    }
    let plan = body["plan"]
        .as_str()
        .map(str::to_string)
        .or_else(|| Some(default_plan.to_string()));
    Some(StoredWebQuota {
        plan,
        source: source.to_string(),
        saved_at_ms: now,
        windows,
    })
}

fn parse_any_ts_ms(v: &Value) -> Option<i64> {
    if let Some(s) = v.as_str() {
        return parse_rfc3339_ms(s);
    }
    as_i64(v).filter(|&n| n > 0).map(epoch_to_ms)
}

fn fmt_compact_tokens(n: f64) -> String {
    if n >= 1_000_000_000.0 {
        format!("{:.2}B", n / 1_000_000_000.0)
    } else if n >= 1_000_000.0 {
        format!("{:.0}M", n / 1_000_000.0)
    } else if n >= 1_000.0 {
        format!("{:.1}K", n / 1_000.0)
    } else {
        format!("{n:.0}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_grok_rate_limits_and_prepaid_credits_without_pct_bar() {
        let now = parse_rfc3339_ms("2026-12-10T00:00:00Z").unwrap();
        let payload = json!({
            "weeklyUsedPercent": 35.0,
            "weeklyResetsAt": "2026-12-16T00:00:00Z",
            "default": {"windowSizeSeconds": 7200, "remainingQueries": 24, "totalQueries": 30},
            "prepaidCredits": 1250
        });
        let parsed = parse_incoming_web_payload("grok-web", &payload, now).unwrap();
        assert_eq!(parsed.windows.len(), 3);
        assert_eq!(parsed.windows[0].used_percent, Some(35.0));
        assert_eq!(parsed.windows[1].used_percent, Some(20.0));
        // Prepaid credits MUST NOT have a percentage bar (`used_percent == None`)!
        assert_eq!(parsed.windows[2].used_percent, None);
        assert_eq!(parsed.windows[2].detail.as_deref(), Some("1250 积分"));
    }

    #[test]
    fn parses_muse_weekly_token_pool_and_bonus_credits() {
        let now = 1_800_000_000_000i64;
        let payload = json!({
            "plan": "Power",
            "weeklyTokensRemaining": 350_000_000.0,
            "weeklyTokensLimit": 500_000_000.0,
            "bonusTokens": 1_000_000_000.0
        });
        let parsed = parse_incoming_web_payload("muse-web", &payload, now).unwrap();
        assert_eq!(parsed.plan.as_deref(), Some("Power"));
        assert_eq!(parsed.windows[0].used_percent, Some(30.0));
        assert_eq!(parsed.windows[0].detail.as_deref(), Some("余 350M / 500M"));
        // Bonus token pack MUST be pure credits without percentage bar!
        assert_eq!(parsed.windows[1].used_percent, None);
        assert_eq!(parsed.windows[1].detail.as_deref(), Some("1.00B 积分"));
    }

    #[test]
    fn parses_intercepted_volcengine_and_aliyun_console_xhr_payloads() {
        let now = parse_rfc3339_ms("2026-12-10T00:00:00Z").unwrap();
        let volc = parse_incoming_web_payload(
            "volcengine-coding",
            &json!({ "Result": { "Data": [{ "ShortTermUsage": 15.0, "WeeklyUsage": 42.0 }] } }),
            now,
        )
        .unwrap();
        assert_eq!(volc.windows.len(), 2);
        assert_eq!(volc.windows[0].used_percent, Some(15.0));

        let ali = parse_incoming_web_payload(
            "aliyun-coding",
            &json!({ "fiveHour": { "used": 90, "limit": 300 }, "weekly": { "used": 500, "limit": 2000 } }),
            now,
        )
        .unwrap();
        assert_eq!(ali.windows.len(), 2);
        assert_eq!(ali.windows[0].used_percent, Some(30.0));
        assert_eq!(ali.windows[1].used_percent, Some(25.0));

        // Exact verbatim rendered DOM text from live Volcengine Ark Coding Plan Pro page!
        let live_dom = "Coding Plan Pro 套餐\n开始时间\n2026-12-08 23:43\n套餐用量限额\n近5小时用量\n即将重置\n0\n%\n0%\n50%\n100%\n近一周用量\n3天1小时后重置\n1.26\n%\n0%\n50%\n100%\n近一月用量\n29天1小时后重置\n0.63\n%\n0%\n50%\n100%";
        let dom_parsed = parse_incoming_web_payload(
            "volcengine-coding",
            &json!({ "domText": live_dom }),
            now,
        )
        .unwrap();
        assert_eq!(dom_parsed.plan.as_deref(), Some("Coding Plan Pro"));
        assert_eq!(dom_parsed.windows.len(), 3);
        assert_eq!(dom_parsed.windows[0].used_percent, Some(0.0));
        assert!((dom_parsed.windows[1].used_percent.unwrap() - 1.26).abs() < 0.001);
        assert_eq!(
            dom_parsed.windows[1].resets_at,
            Some(now + (3 * 86400 + 3600) * 1000)
        );
        assert!((dom_parsed.windows[2].used_percent.unwrap() - 0.63).abs() < 0.001);
    }

    #[test]
    fn marks_stale_web_cache_source_after_24_hours() {
        assert_eq!(
            format_web_cache_source("火山方舟 (Turbo 现有登录静默同步)", 3_600_000),
            "火山方舟 (Turbo 现有登录静默同步)"
        );
        assert_eq!(
            format_web_cache_source("火山方舟 (Turbo 现有登录静默同步)", 9 * 86_400_000 + 5000),
            "火山方舟 (Turbo 现有登录静默同步) · 缓存于 9天前"
        );
    }
}
