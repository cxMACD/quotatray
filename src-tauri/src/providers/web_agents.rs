//! Web-session & Always-On AI Agent quota extractors:
//! - **ChatGPT Web & OpenAI `dots`** (`chatgpt-web` -> `https://chatgpt.com/settings/usage?tab=overview`)
//! - **Claude Web (`claude.ai`)** (`claude-web` -> `https://claude.ai/settings/usage`)
//! - **xAI Grok & `Grok Bot`** (`grok-web` -> `https://grok.com/`)
//! - **Meta `Muse`** (`muse-web` -> `https://muse.ai/`)
//! - **Alibaba Cloud Bailian Coding Plan** (`aliyun-coding` -> `/cn-beijing/subscription/token-plan/personal`)
//! - **Volcengine Ark Coding / Agent Plan** (`volcengine-coding` -> `/ark/region:cn-beijing/subscription/coding-plan`)
//!
//! Includes `4A` Honest Cache TTL Circuit Breaker:
//! - Snapshots older than `WEB_CACHE_HARD_EXPIRE_MS` (`2 hours`) NEVER masquerade as live `100%`/`93%`
//!   healthy blue quota bars when a browser SSO session expires! (Active rate-limited `>= 99.5%`
//!   windows remain pinned until their `resets_at` timestamp actually passes.)

use super::{as_f64, as_i64, codex, coding_plans, read_json, Ctx};
use crate::config::{app_home_dir, atomic_write};
use crate::model::{epoch_to_ms, now_ms, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

/// Maximum age (`2 hours`) a cached web session snapshot can be treated as valid live quota without re-verification.
pub const WEB_CACHE_HARD_EXPIRE_MS: i64 = 2 * 3_600_000;

#[derive(Debug, Clone)]
pub enum WebCacheLookup {
    Fresh(Fetched),
    Expired { age_ms: i64 },
    Missing,
}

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
        "chatgpt-web" => Some((
            "ChatGPT & Dots 用量页",
            "https://chatgpt.com/settings/usage?tab=overview",
        )),
        "claude-web" => Some(("Claude 网页版用量页", "https://claude.ai/settings/usage")),
        "grok-web" => Some(("Grok / Grok Bot", "https://grok.com/")),
        "muse-web" => Some(("Meta Muse", "https://muse.ai/")),
        "aliyun-coding" => Some((
            "阿里云百炼 Coding/Token Plan 订阅页",
            "https://bailian.console.aliyun.com/cn-beijing/subscription/token-plan/personal",
        )),
        "volcengine-coding" => Some((
            "火山方舟 Coding/Agent Plan 订阅页",
            "https://console.volcengine.com/ark/region:cn-beijing/subscription/coding-plan",
        )),
        "vercel-web" => Some((
            "Vercel 综合用量 & AI 套餐",
            "https://vercel.com/~/usage",
        )),
        _ => None,
    }
}

#[cfg(windows)]
pub fn headless_probe_url_for(provider_id: &str) -> Option<(&'static str, &'static str)> {
    match provider_id {
        "chatgpt-web" => Some(("ChatGPT", "https://chatgpt.com/")),
        "claude-web" => Some(("Claude", "https://claude.ai/settings/usage")),
        other => login_url_for(other),
    }
}

fn format_expired_age(age_ms: i64) -> String {
    let hrs = (age_ms / 3_600_000).max(1);
    if hrs >= 24 {
        format!("{} 天前", hrs / 24)
    } else {
        format!("{hrs} 小时前")
    }
}

pub async fn fetch_vercel_web(ctx: &Ctx, token: Option<&str>) -> Result<Fetched, FetchError> {
    if let WebCacheLookup::Fresh(f) = lookup_cached_web_provider("vercel-web", now_ms()) {
        return Ok(f);
    }

    if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
        let resp = ctx
            .http
            .get("https://api.vercel.com/v2/user")
            .bearer_auth(tok)
            .send()
            .await;
        if let Ok(r) = resp
            && r.status().is_success()
            && let Ok(val) = r.json::<Value>().await
        {
            let user = val.get("user").unwrap_or(&val);
            let username = user
                .get("username")
                .and_then(Value::as_str)
                .unwrap_or("Vercel");
            let billing_plan = user
                .pointer("/billing/plan")
                .and_then(Value::as_str)
                .unwrap_or("Pro / Hobby");
            let mut w = QuotaWindow::balance(
                "vercel-plan",
                "当前套餐",
                format!("{billing_plan} · {username}"),
            );
            w.window_seconds = Some(30 * 86_400);
            return Ok(Fetched {
                plan: Some(billing_plan.to_string()),
                source: "Vercel 官方 API Token 直连".into(),
                windows: vec![w],
            });
        }
    }

    match lookup_cached_web_provider("vercel-web", now_ms()) {
        WebCacheLookup::Fresh(f) => Ok(f),
        WebCacheLookup::Expired { age_ms, .. } => Err(FetchError::Failed(format!(
            "Vercel 网页登录缓存已过期（{}），请点「静默读取 / 打开网页 ↗」刷新，或在设置填 Vercel Token",
            format_expired_age(age_ms)
        ))),
        WebCacheLookup::Missing => Err(FetchError::NotConfigured(
            "点击「静默读取现有登录」或「打开网页 ↗」登录 vercel.com/~/usage，也可在设置中填入 Vercel Token".into(),
        )),
    }
}

pub fn parse_vercel_payload(body: &Value, now: i64) -> Option<StoredWebQuota> {
    let dom = body.get("domText").and_then(Value::as_str).unwrap_or("");
    if dom.trim().is_empty() {
        return parse_generic_web_windows(body, "Vercel", "Vercel (浏览器现有凭证同步)", now);
    }

    let lower = dom.to_ascii_lowercase();
    if lower.contains("log in to vercel") && !lower.contains("usage") {
        return None;
    }

    let plan = if lower.contains("enterprise") {
        "Enterprise"
    } else if lower.contains("pro trial") || lower.contains("pro plan") || lower.contains("\npro\n") {
        "Pro"
    } else if lower.contains("hobby") {
        "Hobby"
    } else {
        "Vercel"
    };

    let mut windows: Vec<QuotaWindow> = Vec::new();
    let lines: Vec<&str> = dom
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    // Extract `$used / $limit` included credits (e.g. "$4.20 / $20.00" for Pro / AI Gateway / v0)
    for (i, line) in lines.iter().enumerate() {
        if let Some(slash) = line.find('/') {
            let left = line[..slash].trim();
            let right = line[slash + 1..].trim();
            if let (Some(l_idx), Some(r_idx)) = (left.find('$'), right.find('$')) {
                let used_str: String = left[l_idx + 1..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                let lim_str: String = right[r_idx + 1..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                if let (Ok(u), Ok(lim)) = (used_str.parse::<f64>(), lim_str.parse::<f64>())
                    && lim > 0.0
                    && u >= 0.0
                {
                    let pct = ((u / lim) * 100.0).clamp(0.0, 100.0);
                    let prev_lbl = i
                        .checked_sub(1)
                        .and_then(|k| lines.get(k))
                        .copied()
                        .unwrap_or("Included Credits");
                    let label = if prev_lbl.to_ascii_lowercase().contains("ai") {
                        "AI Gateway / 信用额度"
                    } else if prev_lbl.to_ascii_lowercase().contains("v0") {
                        "v0 额度"
                    } else {
                        "套餐信用额度"
                    };
                    if !windows.iter().any(|w| w.label == label) {
                        let mut w = QuotaWindow::percent(
                            &format!("vercel-credit-{}", windows.len()),
                            label,
                            pct,
                        );
                        w.window_seconds = Some(30 * 86_400);
                        w.detail = Some(format!("${u:.2} / ${lim:.0}"));
                        windows.push(w);
                    }
                }
            }
        }
    }

    // Extract named Vercel usage metrics with `%` (Fast Data Transfer, Edge Requests, Function Invocations, etc.)
    let metric_specs: &[(&str, &str)] = &[
        ("fast data transfer", "带宽流量 (Fast Data)"),
        ("edge requests", "边缘请求 (Edge Req)"),
        ("function invocations", "函数调用 (Functions)"),
        ("fluid active cpu", "Fluid Active CPU"),
        ("ai gateway", "AI Gateway 用量"),
        ("v0", "v0 套餐用量"),
        ("build", "构建时长 (Build)"),
    ];
    for (i, line) in lines.iter().enumerate() {
        let ll = line.to_ascii_lowercase();
        for &(needle, cn_label) in metric_specs {
            if !ll.contains(needle) || windows.iter().any(|w| w.label == cn_label) {
                continue;
            }
            let scan_end = (i + 4).min(lines.len());
            for cand in &lines[i..scan_end] {
                if let Some(pct_pos) = cand.find('%') {
                    let prefix = cand[..pct_pos].trim();
                    let num_str: String = prefix
                        .chars()
                        .rev()
                        .take_while(|c| c.is_ascii_digit() || *c == '.')
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect();
                    if let Ok(pct) = num_str.parse::<f64>()
                        && (0.0..=100.0).contains(&pct)
                    {
                        let mut w = QuotaWindow::percent(
                            &format!("vercel-metric-{}", windows.len()),
                            cn_label,
                            pct,
                        );
                        w.window_seconds = Some(30 * 86_400);
                        windows.push(w);
                        break;
                    }
                }
            }
        }
    }

    if windows.is_empty() {
        return None;
    }

    windows.truncate(4);
    Some(StoredWebQuota {
        plan: Some(plan.to_string()),
        source: "Vercel (浏览器现有登录静默同步)".into(),
        saved_at_ms: now,
        windows,
    })
}

pub async fn fetch_chatgpt_web(ctx: &Ctx) -> Result<Fetched, FetchError> {
    match lookup_cached_web_provider("chatgpt-web", now_ms()) {
        WebCacheLookup::Fresh(f) => return Ok(f),
        WebCacheLookup::Expired { age_ms, .. } => {
            if let Some(mut f) = codex::fetch_local_only(ctx) {
                f.source = "ChatGPT & Dots 本地会话共享池".into();
                return Ok(f);
            }
            return Err(FetchError::Failed(format!(
                "网页登录缓存已过期（上次同步于 {}），请点「静默读取」或重新登录网页",
                format_expired_age(age_ms)
            )));
        }
        WebCacheLookup::Missing => {}
    }
    if let Some(mut f) = codex::fetch_local_only(ctx) {
        f.source = "ChatGPT & Dots 本地会话共享池".into();
        return Ok(f);
    }
    Err(FetchError::NotConfigured(
        "点击「静默读取现有登录」直接后台读取浏览器已登录的 ChatGPT 额度（无需开新网页）".into(),
    ))
}

pub async fn fetch_claude_web() -> Result<Fetched, FetchError> {
    match lookup_cached_web_provider("claude-web", now_ms()) {
        WebCacheLookup::Fresh(f) => Ok(f),
        WebCacheLookup::Expired { age_ms, .. } => Err(FetchError::Failed(format!(
            "Claude 网页会话缓存已过期（上次同步于 {}），请点「静默读取」或重新登录 claude.ai",
            format_expired_age(age_ms)
        ))),
        WebCacheLookup::Missing => Err(FetchError::NotConfigured(
            "点击「静默读取现有登录」直接后台读取浏览器已登录的 claude.ai 网页额度".into(),
        )),
    }
}

pub async fn fetch_grok_web() -> Result<Fetched, FetchError> {
    match lookup_cached_web_provider("grok-web", now_ms()) {
        WebCacheLookup::Fresh(f) => Ok(f),
        WebCacheLookup::Expired { age_ms, .. } => Err(FetchError::Failed(format!(
            "Grok 网页会话缓存已过期（上次同步于 {}），请点「静默读取」刷新",
            format_expired_age(age_ms)
        ))),
        WebCacheLookup::Missing => Err(FetchError::NotConfigured(
            "点击「静默读取现有登录」直接后台读取浏览器已登录的 Grok 额度（无需开新网页）".into(),
        )),
    }
}

pub async fn fetch_muse_web() -> Result<Fetched, FetchError> {
    match lookup_cached_web_provider("muse-web", now_ms()) {
        WebCacheLookup::Fresh(f) => return Ok(f),
        WebCacheLookup::Expired { age_ms, .. } => {
            return Err(FetchError::Failed(format!(
                "Meta Muse 网页会话缓存已过期（上次同步于 {}），请点「静默读取」刷新",
                format_expired_age(age_ms)
            )));
        }
        WebCacheLookup::Missing => {}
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
        "点击「静默读取现有登录」直接后台读取浏览器已登录的 Meta Muse 额度".into(),
    ))
}

/// Strict TTL-aware cache lookup (`4A`):
/// - Fresh (`<= 2 hours`): returns `WebCacheLookup::Fresh(Fetched)`.
/// - Active rate-limit (`used_percent >= 99.5` with `resets_at > now`): stays `Fresh` until `resets_at` passes!
/// - Expired (`> 2 hours` without refresh): returns `WebCacheLookup::Expired` so stale `93%` caches NEVER fake full quota!
pub fn lookup_cached_web_provider(provider_id: &str, now: i64) -> WebCacheLookup {
    let all = load_all_stored();
    let Some(item) = all.get(provider_id) else {
        return WebCacheLookup::Missing;
    };
    if item.windows.is_empty() {
        return WebCacheLookup::Missing;
    }

    let age_ms = (now - item.saved_at_ms).max(0);
    let has_active_throttle = item.windows.iter().any(|w| {
        w.used_percent.is_some_and(|u| u >= 99.5)
            && w.resets_at.is_some_and(|r| r > now)
    });

    if age_ms > WEB_CACHE_HARD_EXPIRE_MS && !has_active_throttle {
        return WebCacheLookup::Expired { age_ms };
    }

    let wins: Vec<QuotaWindow> = item
        .windows
        .iter()
        .cloned()
        .map(|mut w| {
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

    let source = format_web_cache_source(&item.source, age_ms);
    WebCacheLookup::Fresh(Fetched {
        plan: item.plan.clone(),
        source,
        windows: wins,
    })
}

pub fn format_web_cache_source(base_source: &str, age_ms: i64) -> String {
    const DAY_MS: i64 = 86_400_000;
    const MIN_MS: i64 = 60_000;
    if age_ms >= DAY_MS {
        let days = age_ms / DAY_MS;
        format!("{base_source} · 缓存于 {days}天前")
    } else if age_ms >= 30 * MIN_MS {
        let mins = age_ms / MIN_MS;
        format!("{base_source} · 缓存于 {mins}分钟前")
    } else {
        base_source.to_string()
    }
}

pub fn parse_incoming_web_payload(
    provider_id: &str,
    body: &Value,
    now: i64,
) -> Option<StoredWebQuota> {
    // Reject SSO login redirect pages immediately so expired sessions never overwrite valid structures
    if let Some(url) = body.get("url").and_then(Value::as_str) {
        let u = url.to_ascii_lowercase();
        if u.contains("account.aliyun.com")
            || u.contains("passport.aliyun.com")
            || u.contains("login.aliyun.com")
            || u.contains("signin.volcengine.com")
            || u.contains("vercel.com/login")
            || u.contains("vercel.com/signup")
            || u.contains("/auth/login")
            || u.contains("/login?")
        {
            return None;
        }
    }

    match provider_id {
        "chatgpt-web" => parse_chatgpt_payload(body, now),
        "claude-web" => parse_claude_web_payload(body, now),
        "grok-web" => parse_grok_payload(body, now),
        "muse-web" => parse_muse_payload(body, now),
        "vercel-web" => parse_vercel_payload(body, now),
        "aliyun-coding" => {
            if let Some(xhr_arr) = body.get("xhrPayloads").and_then(Value::as_array) {
                for xhr in xhr_arr {
                    let api_parsed = coding_plans::parse_aliyun_coding(xhr, now);
                    if !api_parsed.windows.is_empty() {
                        return Some(StoredWebQuota {
                            plan: api_parsed.plan,
                            source: "阿里云百炼 (控制台接口实时同步)".into(),
                            saved_at_ms: now,
                            windows: api_parsed.windows,
                        });
                    }
                }
            }
            if let Some(dom) = body.get("domText").and_then(Value::as_str)
                && let Some(parsed) = parse_console_dom_text("aliyun-coding", dom, now)
            {
                return Some(parsed);
            }
            let api_parsed = coding_plans::parse_aliyun_coding(body, now);
            if !api_parsed.windows.is_empty() {
                return Some(StoredWebQuota {
                    plan: api_parsed.plan,
                    source: "阿里云百炼 (浏览器现有凭证同步)".into(),
                    saved_at_ms: now,
                    windows: api_parsed.windows,
                });
            }
            parse_generic_web_windows(
                body,
                "百炼 Coding Plan",
                "阿里云百炼 (浏览器现有凭证同步)",
                now,
            )
        }
        "volcengine-coding" => {
            if let Some(xhr_arr) = body.get("xhrPayloads").and_then(Value::as_array) {
                for xhr in xhr_arr {
                    let volc_parsed = coding_plans::parse_volcengine_seat_usages(xhr, None);
                    if !volc_parsed.windows.is_empty() {
                        return Some(StoredWebQuota {
                            plan: volc_parsed.plan,
                            source: "火山方舟 (控制台接口实时同步)".into(),
                            saved_at_ms: now,
                            windows: volc_parsed.windows,
                        });
                    }
                }
            }
            if let Some(dom) = body.get("domText").and_then(Value::as_str)
                && let Some(parsed) = parse_console_dom_text("volcengine-coding", dom, now)
            {
                return Some(parsed);
            }
            let volc_parsed = coding_plans::parse_volcengine_seat_usages(body, None);
            if !volc_parsed.windows.is_empty() {
                return Some(StoredWebQuota {
                    plan: volc_parsed.plan,
                    source: "火山方舟 (浏览器现有凭证同步)".into(),
                    saved_at_ms: now,
                    windows: volc_parsed.windows,
                });
            }
            let generic_api = coding_plans::parse_aliyun_coding(body, now);
            if !generic_api.windows.is_empty() {
                return Some(StoredWebQuota {
                    plan: Some("方舟 Coding Plan".into()),
                    source: "火山方舟 (浏览器现有凭证同步)".into(),
                    saved_at_ms: now,
                    windows: generic_api.windows,
                });
            }
            parse_generic_web_windows(
                body,
                "方舟 Coding Plan",
                "火山方舟 (浏览器现有凭证同步)",
                now,
            )
        }
        _ => None,
    }
}

fn contains_rate_limit_marker(s: &str) -> bool {
    const MARKERS: &[&str] = &[
        "已限流",
        "限流中",
        "触发限流",
        "已达上限",
        "达到上限",
        "达到限额",
        "超出限额",
        "额度已用完",
        "套餐额度已用完",
        "已耗尽",
        "请求受限",
        "暂停服务",
        "Throttling",
        "QuotaExhausted",
    ];
    MARKERS.iter().any(|m| s.contains(m))
}

/// Parses real multi-line rendered DOM text from Alibaba Cloud Bailian Token/Coding Plan and Volcengine Ark Coding/Agent Plan.
/// Fixes `剩余 X%` vs `已用 X%` inversion AND detects explicit rate-limit banners across all 3 windows (`5h` / `weekly` / `monthly`).
pub fn parse_console_dom_text(provider_id: &str, text: &str, now: i64) -> Option<StoredWebQuota> {
    if text.contains("您当前处于未登录状态")
        || text.contains("扫码登录") && text.contains("密码登录")
        || text.contains("您还未订阅 Token Plan")
        || text.contains("您还未订阅 Coding Plan")
    {
        return None;
    }

    let plan = if text.contains("Agent Plan") {
        Some("方舟 Agent Plan".into())
    } else if text.contains("Coding Plan Pro") {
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
            &[
                "近5小时用量",
                "近 5 小时用量",
                "5小时用量",
                "5 小时用量",
                "5小时限额",
                "5 小时限额",
                "5小时额度",
                "近5小时",
                "近 5 小时",
                "每5小时",
                "每 5 小时",
                "5小时窗口",
                "动态窗口",
            ],
        ),
        (
            "weekly",
            "每周限额",
            7 * 86400,
            &[
                "近一周用量",
                "近 1 周用量",
                "每周限额",
                "每周用量",
                "本周用量",
                "周用量",
                "周额度",
                "每周额度",
            ],
        ),
        (
            "monthly",
            "每月限额",
            30 * 86400,
            &[
                "近一月用量",
                "近 1 月用量",
                "每月限额",
                "每月用量",
                "本月用量",
                "月用量",
                "月额度",
                "每月额度",
            ],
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

        let raw_after: String = text[pos + kw.len()..].chars().take(220).collect();
        let boundary = [
            "近5小时", "近 5 小时", "5小时用量", "5小时限额", "每5小时",
            "近一周", "近 1 周", "每周限额", "每周用量", "本周用量", "周用量",
            "近一月", "近 1 月", "每月限额", "每月用量", "本月用量", "月用量",
            "开始使用", "使用指南", "常见问题",
        ]
        .iter()
        .filter_map(|b| raw_after.find(b).filter(|&i| i > 0))
        .min()
        .unwrap_or(raw_after.len());
        let after = &raw_after[..boundary];
        let (reset_ms, metric_slice) = extract_zh_reset_and_tail(after, now);
        let section_throttled = contains_rate_limit_marker(after);

        if section_throttled {
            windows.push(
                QuotaWindow::percent(id, label, 100.0)
                    .resets(reset_ms)
                    .window(Some(*secs))
                    .with_detail(Some("已触发限流".into())),
            );
        } else if let Some((used, limit, is_rem_fraction)) = extract_first_fraction_semantic(metric_slice) {
            let actual_used = if is_rem_fraction {
                (limit - used).clamp(0.0, limit)
            } else {
                used.clamp(0.0, limit)
            };
            let rem = (limit - actual_used).max(0.0);
            windows.push(
                QuotaWindow::percent_expiring(id, label, (actual_used / limit) * 100.0, reset_ms, now)
                    .window(Some(*secs))
                    .with_detail(Some(format!("剩余 {rem:.0} / {limit:.0}"))),
            );
        } else if let Some(used_pct) = extract_first_percentage_as_used(metric_slice) {
            windows.push(
                QuotaWindow::percent_expiring(id, label, used_pct, reset_ms, now)
                    .window(Some(*secs)),
            );
        }
    }

    // If the console page explicitly shows a rate-limit banner ("已限流 / 已达上限 / 额度已用完")
    // while none of the parsed sub-windows reflected 100% (e.g. 5h burst banner outside monthly card),
    // inject or elevate the 5h burst throttle window to 100% so QuotaTray NEVER shows fake full quota!
    let page_throttled = contains_rate_limit_marker(text);
    if page_throttled && !windows.iter().any(|w| w.used_percent.is_some_and(|p| p >= 99.5)) {
        if let Some(w5) = windows.iter_mut().find(|w| w.id == "5h") {
            w5.used_percent = Some(100.0);
            w5.detail = Some("已触发限流".into());
        } else {
            windows.insert(
                0,
                QuotaWindow::percent("5h", "5 小时限流窗口", 100.0)
                    .window(Some(5 * 3600))
                    .with_detail(Some("已触发限流".into())),
            );
        }
    }

    if windows.is_empty() {
        return None;
    }

    let source = if provider_id == "volcengine-coding" {
        "火山方舟 (浏览器现有登录静默同步)"
    } else {
        "阿里云百炼 (浏览器现有登录静默同步)"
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

/// Extracts percentage and normalizes to **`used_percent`**:
/// If preceded by `"剩余"` / `"余量"` / `"可用"` / `"left"` / `"remaining"`, converts `100.0 - val`!
fn extract_first_percentage_as_used(s: &str) -> Option<f64> {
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
    if !(0.0..=100.0).contains(&val) {
        return None;
    }
    let prefix_end = before.len().saturating_sub(num_str.len());
    let context: String = before[..prefix_end]
        .chars()
        .rev()
        .take(16)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let after_pct: String = s[pct_idx + 1..].chars().take(12).collect();
    let combined = format!("{context} {after_pct}").to_ascii_lowercase();
    let is_remaining = (context.contains("剩余")
        || context.contains("余量")
        || context.contains("可用")
        || combined.contains("left")
        || combined.contains("remaining"))
        && !context.contains("已用")
        && !context.contains("已使用");

    Some(if is_remaining {
        (100.0 - val).clamp(0.0, 100.0)
    } else {
        val
    })
}

fn extract_first_fraction_semantic(s: &str) -> Option<(f64, f64, bool)> {
    let slash = s.find('/')?;
    let pct_pos = s.find('%').unwrap_or(usize::MAX);
    if slash > pct_pos {
        return None;
    }
    let left = s[..slash].trim_end();
    let right = s[slash + 1..].trim_start();
    let a_raw: String = left
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let a_str: String = a_raw.chars().filter(|c| *c != ',').collect();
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
    let prefix_end = left.len().saturating_sub(a_raw.len());
    let ctx: String = left[..prefix_end]
        .chars()
        .rev()
        .take(14)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let is_remaining = (ctx.contains("剩余") || ctx.contains("可用") || ctx.contains("余"))
        && !ctx.contains("已用")
        && !ctx.contains("已使用");
    Some((a, b, is_remaining))
}

fn parse_claude_web_payload(body: &Value, now: i64) -> Option<StoredWebQuota> {
    let mut windows = Vec::new();
    let plan = body
        .get("plan")
        .or_else(|| body.get("tier"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| Some("Claude Web".into()));

    // 1. Structured `/api/organizations/{id}/usage` or OAuth-like `{ five_hour, seven_day }`
    for (key, id, label, secs) in [
        ("five_hour", "5h", "5 小时对话窗口", 5 * 3600i64),
        ("seven_day", "weekly", "每周总额度", 7 * 86_400i64),
    ] {
        if let Some(node) = body.get(key)
            && let Some(u) = node
                .get("utilization")
                .or_else(|| node.get("usedPercent"))
                .and_then(as_f64)
        {
            let pct = if u <= 1.0 && node.get("usedPercent").is_none() && node.get("isFraction").and_then(Value::as_bool) == Some(true) {
                u * 100.0
            } else {
                u
            };
            let reset = node
                .get("resets_at")
                .or_else(|| node.get("resetsAt"))
                .and_then(parse_any_ts_ms);
            windows.push(
                QuotaWindow::percent_expiring(id, label, pct, reset, now).window(Some(secs)),
            );
        }
    }

    // 2. Rendered DOM text from `https://claude.ai/settings/usage`
    if windows.is_empty()
        && let Some(dom) = body.get("domText").and_then(Value::as_str)
    {
        for (kw, id, label, secs) in [
            ("Current session", "5h", "5 小时会话窗口", 5 * 3600i64),
            ("当前会话", "5h", "5 小时会话窗口", 5 * 3600i64),
            ("All models", "weekly", "每周（全部模型）", 7 * 86_400i64),
            ("Weekly limits", "weekly", "每周限额", 7 * 86_400i64),
        ] {
            if windows.iter().any(|w: &QuotaWindow| w.id == id) {
                continue;
            }
            if let Some(pos) = dom.find(kw) {
                let slice: String = dom[pos + kw.len()..].chars().take(160).collect();
                if let Some(pct) = extract_first_percentage_as_used(&slice) {
                    windows.push(QuotaWindow::percent(id, label, pct).window(Some(secs)));
                }
            }
        }
    }

    if windows.is_empty() {
        return parse_generic_web_windows(body, "Claude Web", "claude.ai 网页实时会话", now);
    }

    Some(StoredWebQuota {
        plan,
        source: "claude.ai 网页实时会话".into(),
        saved_at_ms: now,
        windows,
    })
}

fn parse_chatgpt_payload(body: &Value, now: i64) -> Option<StoredWebQuota> {
    if body.get("rate_limit").is_some() {
        let mut f = codex::parse_api(body);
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
    parse_generic_web_windows(body, "ChatGPT & Dots", "chatgpt.com 网页会话", now)
}

fn parse_grok_payload(body: &Value, now: i64) -> Option<StoredWebQuota> {
    let mut windows = Vec::new();
    let mut plan = body["plan"]
        .as_str()
        .or_else(|| body["tier"].as_str())
        .map(str::to_string);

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
        assert_eq!(parsed.windows[1].used_percent, None);
        assert_eq!(parsed.windows[1].detail.as_deref(), Some("1.00B 积分"));
    }

    #[test]
    fn parses_aliyun_rate_limited_banner_and_remaining_vs_used_semantics() {
        let now = parse_rfc3339_ms("2026-12-23T08:00:00Z").unwrap();
        // Case 1: Monthly still has 92.71% left (`已用 7.29%`), while 5h or banner says `已限流`!
        let throttled_dom = "百炼 Coding Plan\n状态：已限流\n每5小时\n1小时20分钟后重置\n剩余 0%\n每月限额\n已用 7.29%";
        let p1 = parse_incoming_web_payload(
            "aliyun-coding",
            &json!({ "url": "https://bailian.console.aliyun.com/cn-beijing/subscription/token-plan/personal", "domText": throttled_dom }),
            now,
        )
        .unwrap();
        assert_eq!(p1.windows[0].id, "5h");
        assert_eq!(p1.windows[0].used_percent, Some(100.0));
        assert!((p1.windows[1].used_percent.unwrap() - 7.29).abs() < 0.01);

        // Case 2: Remaining % (`剩余 7.29%`) MUST convert to `used = 92.71%`, NOT `7.29%` used!
        let rem_dom = "百炼 Token Plan\n每月限额\n剩余 7.29%";
        let p2 = parse_console_dom_text("aliyun-coding", rem_dom, now).unwrap();
        assert!((p2.windows[0].used_percent.unwrap() - 92.71).abs() < 0.01);

        // Case 3: Redirected to `account.aliyun.com/login` MUST be rejected!
        let login_redir = parse_incoming_web_payload(
            "aliyun-coding",
            &json!({ "url": "https://account.aliyun.com/login/login_aliyun", "domText": "每月限额 10%" }),
            now,
        );
        assert!(login_redir.is_none());
    }

    #[test]
    fn parses_intercepted_volcengine_and_claude_web_payloads() {
        let now = parse_rfc3339_ms("2026-12-10T00:00:00Z").unwrap();
        let live_dom = "Coding Plan Pro 套餐\n近5小时用量\n即将重置\n0\n%\n近一周用量\n3天1小时后重置\n1.26\n%\n近一月用量\n29天1小时后重置\n0.63\n%";
        let dom_parsed = parse_incoming_web_payload(
            "volcengine-coding",
            &json!({ "domText": live_dom }),
            now,
        )
        .unwrap();
        assert_eq!(dom_parsed.windows.len(), 3);
        assert!((dom_parsed.windows[1].used_percent.unwrap() - 1.26).abs() < 0.001);

        let claude_dom = parse_incoming_web_payload(
            "claude-web",
            &json!({ "domText": "Plan usage limits\nCurrent session\nResets in 2 hr\n42% used\nWeekly limits\nAll models\n18% used" }),
            now,
        )
        .unwrap();
        assert_eq!(claude_dom.windows.len(), 2);
        assert_eq!(claude_dom.windows[0].used_percent, Some(42.0));
        assert_eq!(claude_dom.windows[1].used_percent, Some(18.0));
    }

    #[test]
    fn marks_stale_web_cache_source() {
        assert_eq!(
            format_web_cache_source("火山方舟", 45 * 60_000),
            "火山方舟 · 缓存于 45分钟前"
        );
        assert_eq!(
            format_web_cache_source("火山方舟", 9 * 86_400_000 + 5000),
            "火山方舟 · 缓存于 9天前"
        );
    }

    #[test]
    fn parses_vercel_usage_credits_and_metrics_and_rejects_login_redirect() {
        let now = 1_798_200_000_000;
        assert!(
            parse_incoming_web_payload(
                "vercel-web",
                &json!({ "url": "https://vercel.com/login?next=%2F~%2Fusage", "domText": "Log in to Vercel" }),
                now,
            )
            .is_none()
        );
        let parsed = parse_incoming_web_payload(
            "vercel-web",
            &json!({
                "url": "https://vercel.com/~/usage",
                "domText": "Pro Plan\nIncluded Credits\n$4.20 / $20.00\nFast Data Transfer\n38%\nAI Gateway\n12%"
            }),
            now,
        )
        .unwrap();
        assert_eq!(parsed.plan.as_deref(), Some("Pro"));
        assert_eq!(parsed.windows.len(), 3);
        assert!((parsed.windows[0].used_percent.unwrap() - 21.0).abs() < 0.1);
        assert_eq!(parsed.windows[0].detail.as_deref(), Some("$4.20 / $20"));
        assert_eq!(parsed.windows[1].used_percent, Some(38.0));
        assert_eq!(parsed.windows[2].used_percent, Some(12.0));
    }
}
