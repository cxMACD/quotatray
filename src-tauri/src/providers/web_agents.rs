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

use super::{as_f64, as_i64, codex, read_json, Ctx};
use crate::config::{app_home_dir, atomic_write};
use crate::model::{epoch_to_ms, now_ms, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

pub const TITLE_PREFIX: &str = "__QT_QUOTA__:";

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
        "chatgpt-web" => Some(("ChatGPT & Dots 登录同步", "https://chatgpt.com/#settings/usage")),
        "grok-web" => Some(("Grok / Grok Bot 登录同步", "https://grok.com/")),
        "muse-web" => Some(("Meta Muse 登录同步", "https://muse.ai/")),
        _ => None,
    }
}

pub async fn fetch_chatgpt_web(ctx: &Ctx) -> Result<Fetched, FetchError> {
    if let Some(f) = read_cached_web_provider("chatgpt-web", now_ms()) {
        return Ok(f);
    }
    // Zero-config fallback if local Codex ChatGPT OAuth session already has shared ChatGPT/Dots pool data
    if let Some(mut f) = codex::fetch_local_only(ctx) {
        f.source = "ChatGPT & Dots 本地会话共享池".into();
        return Ok(f);
    }
    Err(FetchError::NotConfigured(
        "点击「登录网页同步」连接 chatgpt.com 获取 ChatGPT 与 Dots 周/5h 额度".into(),
    ))
}

pub async fn fetch_grok_web() -> Result<Fetched, FetchError> {
    if let Some(f) = read_cached_web_provider("grok-web", now_ms()) {
        return Ok(f);
    }
    Err(FetchError::NotConfigured(
        "点击「登录网页同步」连接 grok.com 获取 SuperGrok / Grok Bot 周池与窗口额度".into(),
    ))
}

pub async fn fetch_muse_web() -> Result<Fetched, FetchError> {
    if let Some(f) = read_cached_web_provider("muse-web", now_ms()) {
        return Ok(f);
    }
    // Optional local Muse config check (`~/.muse/quota.json` if Muse CLI/agent writes local state)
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
        "点击「登录网页同步」连接 muse.ai 获取 Meta Muse 每周 Token 额度与积分".into(),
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

    Some(Fetched {
        plan: item.plan.clone(),
        source: item.source.clone(),
        windows: wins,
    })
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
        _ => None,
    }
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

/// Read-only same-origin probe script injected ONLY into the user-initiated web login/sync window.
/// Communicates exclusively via `document.title = "__QT_QUOTA__:<provider>:<json>"` (zero Tauri IPC exposure).
pub fn probe_script_for(provider_id: &str) -> String {
    match provider_id {
        "chatgpt-web" => r#"
(function() {
  if (window.__qtChatgptProbed) return;
  window.__qtChatgptProbed = true;
  function emit(obj) {
    const prev = document.title;
    document.title = "__QT_QUOTA__:chatgpt-web:" + JSON.stringify(obj);
    setTimeout(() => { if (document.title.startsWith("__QT_QUOTA__:")) document.title = prev; }, 120);
  }
  async function probe() {
    try {
      const sResp = await fetch("/api/auth/session", { credentials: "include" });
      if (!sResp.ok) return false;
      const sess = await sResp.json();
      const tok = sess && sess.accessToken;
      if (!tok) return false;
      const uResp = await fetch("/backend-api/wham/usage", {
        headers: { "Authorization": "Bearer " + tok, "Accept": "application/json" },
        credentials: "include"
      });
      if (uResp.ok) {
        const usage = await uResp.json();
        if (usage && (usage.rate_limit || usage.credits)) {
          emit(usage);
          return true;
        }
      }
    } catch (_) {}
    return false;
  }
  let tries = 0;
  const iv = setInterval(async () => {
    tries++;
    if (await probe() || tries > 45) clearInterval(iv);
  }, 2200);
  setTimeout(probe, 900);
})();
"#
        .to_string(),

        "grok-web" => r#"
(function() {
  if (window.__qtGrokProbed) return;
  window.__qtGrokProbed = true;
  function emit(obj) {
    const prev = document.title;
    document.title = "__QT_QUOTA__:grok-web:" + JSON.stringify(obj);
    setTimeout(() => { if (document.title.startsWith("__QT_QUOTA__:")) document.title = prev; }, 120);
  }
  async function askLimit(kind) {
    try {
      const r = await fetch("/rest/rate-limits", {
        method: "POST",
        headers: { "Content-Type": "application/json", "Accept": "application/json" },
        credentials: "include",
        body: JSON.stringify({ requestKind: kind, modelName: "grok-3" })
      });
      if (r.ok) return await r.json();
    } catch (_) {}
    return null;
  }
  async function probe() {
    const [defLim, reaLim] = await Promise.all([askLimit("DEFAULT"), askLimit("REASONING")]);
    if (defLim && typeof defLim.remainingQueries === "number") {
      emit({ default: defLim, reasoning: reaLim });
      return true;
    }
    // Fallback: scan visible weekly usage percentage on grok.com/dashboard or settings
    const text = document.body ? document.body.innerText : "";
    const m = text.match(/(\d{1,3}(?:\.\d+)?)\s*%\s*(?:used|remaining|剩余|已用)/i);
    if (m) {
      const val = parseFloat(m[1]);
      const isRem = /remaining|剩余/i.test(m[0]);
      emit({ weeklyUsedPercent: isRem ? Math.max(0, 100 - val) : val, plan: "Grok" });
      return true;
    }
    return false;
  }
  let tries = 0;
  const iv = setInterval(async () => {
    tries++;
    if (await probe() || tries > 45) clearInterval(iv);
  }, 2400);
  setTimeout(probe, 1200);
})();
"#
        .to_string(),

        "muse-web" => r#"
(function() {
  if (window.__qtMuseProbed) return;
  window.__qtMuseProbed = true;
  function emit(obj) {
    const prev = document.title;
    document.title = "__QT_QUOTA__:muse-web:" + JSON.stringify(obj);
    setTimeout(() => { if (document.title.startsWith("__QT_QUOTA__:")) document.title = prev; }, 120);
  }
  async function probe() {
    for (const ep of ["/api/usage", "/api/v1/usage", "/api/billing/usage", "/api/account/usage"]) {
      try {
        const r = await fetch(ep, { credentials: "include", headers: { "Accept": "application/json" } });
        if (r.ok) {
          const d = await r.json();
          if (d && (d.weeklyUsedPercent != null || d.usedTokens != null || d.weeklyTokensRemaining != null || d.windows)) {
            emit(d.data || d);
            return true;
          }
        }
      } catch (_) {}
    }
    // Inspect visible weekly token meter (e.g. "120M / 500M tokens" or "76% remaining")
    const text = document.body ? document.body.innerText : "";
    const mTok = text.match(/(\d+(?:\.\d+)?)\s*([MBK])\s*\/\s*(\d+(?:\.\d+)?)\s*([MBK])\s*tokens?/i);
    if (mTok) {
      const mult = (u) => u.toUpperCase() === "B" ? 1e9 : u.toUpperCase() === "M" ? 1e6 : 1e3;
      const a = parseFloat(mTok[1]) * mult(mTok[2]);
      const b = parseFloat(mTok[3]) * mult(mTok[4]);
      if (b > 0) {
        emit({ weeklyTokensUsed: a, weeklyTokensLimit: b, plan: b >= 2e9 ? "Maximum" : b >= 4e8 ? "Power" : "Free" });
        return true;
      }
    }
    const mPct = text.match(/(\d{1,3}(?:\.\d+)?)\s*%\s*(?:used|remaining|剩余|已用)/i);
    if (mPct) {
      const val = parseFloat(mPct[1]);
      const isRem = /remaining|剩余/i.test(mPct[0]);
      emit({ weeklyUsedPercent: isRem ? Math.max(0, 100 - val) : val, plan: "Muse" });
      return true;
    }
    return false;
  }
  let tries = 0;
  const iv = setInterval(async () => {
    tries++;
    if (await probe() || tries > 45) clearInterval(iv);
  }, 2400);
  setTimeout(probe, 1400);
})();
"#
        .to_string(),

        _ => String::new(),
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
}
