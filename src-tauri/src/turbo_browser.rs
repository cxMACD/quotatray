//! Turbo Browser launcher, Manifest V3 dual-world (`MAIN` XHR/Fetch hook + `ISOLATED` DOM scanner)
//! companion sync extension, and full-frame HTTP loopback quota bridge (`127.0.0.1:19321`).
//!
//! Guarantees:
//! - Never spawns Tauri's embedded `WebviewWindow` automated browser (zero UI-thread deadlock).
//! - Automatically loads `QuotaTray Turbo Sync` into `turbo.exe` via persistent `--user-data-dir` +
//!   `--load-extension` whenever the user's default Turbo profile does not already have the extension,
//!   so clicking "Sync via Turbo" works on the VERY FIRST CLICK without manual extension installation!

use crate::config::{app_home_dir, atomic_write};
use crate::model::now_ms;
use crate::providers::web_agents;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

pub const BRIDGE_PORT: u16 = 19321;

pub fn extension_dir() -> PathBuf {
    app_home_dir().join("turbo-extension")
}

pub fn turbo_sync_profile_dir() -> PathBuf {
    app_home_dir().join("turbo-sync-profile")
}

/// Locates the user's installed Turbo Browser (`turbo.exe`) on Windows without spawning child processes.
pub fn find_turbo_executable() -> Option<PathBuf> {
    if let Some(custom) = std::env::var_os("QUOTATRAY_BROWSER") {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p);
        }
    }

    #[cfg(windows)]
    {
        let mut lnk_candidates = Vec::new();
        if let Some(roaming) = dirs::config_dir() {
            lnk_candidates.push(
                roaming
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs")
                    .join("Turbo.lnk"),
            );
        }
        if let Ok(pd) = std::env::var("ProgramData") {
            lnk_candidates.push(
                PathBuf::from(pd)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs")
                    .join("Turbo.lnk"),
            );
        }
        for lnk in lnk_candidates {
            if let Some(target) = extract_exe_from_lnk(&lnk, "turbo.exe")
                && target.is_file()
            {
                return Some(target);
            }
        }

        let mut candidates = vec![
            PathBuf::from(r"F:\程序\turbo\turbo.exe"),
            PathBuf::from(r"D:\程序\turbo\turbo.exe"),
            PathBuf::from(r"E:\程序\turbo\turbo.exe"),
            PathBuf::from(r"C:\Program Files\Turbo\turbo.exe"),
            PathBuf::from(r"C:\Program Files (x86)\Turbo\turbo.exe"),
        ];
        if let Some(local) = dirs::data_local_dir() {
            candidates.push(local.join("Turbo").join("Application").join("turbo.exe"));
            candidates.push(local.join("Turbo").join("turbo.exe"));
        }
        for p in candidates {
            if p.is_file() {
                return Some(p);
            }
        }
    }

    None
}

/// Checks whether the user has manually loaded `QuotaTray Turbo Sync` into their default Turbo Browser profile.
#[cfg(windows)]
fn is_extension_in_default_turbo_profile() -> bool {
    let Some(local) = dirs::data_local_dir() else {
        return false;
    };
    let pref = local
        .join("Turbo")
        .join("User Data")
        .join("Default")
        .join("Preferences");
    std::fs::read_to_string(pref)
        .map(|s| s.contains("QuotaTray Turbo Sync") || s.contains("turbo-extension"))
        .unwrap_or(false)
}

#[cfg(any(windows, test))]
pub fn extract_exe_from_lnk(lnk_path: &Path, exe_suffix: &str) -> Option<PathBuf> {
    let bytes = std::fs::read(lnk_path).ok()?;
    let suffix_lower = exe_suffix.to_ascii_lowercase();

    for offset in [0usize, 1usize] {
        if bytes.len() < offset + 8 {
            continue;
        }
        let u16s: Vec<u16> = bytes[offset..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let mut cur = Vec::new();
        for ch in u16s {
            if ch != 0 && ch >= 0x20 {
                cur.push(ch);
            } else {
                if cur.len() >= 6
                    && let Ok(s) = String::from_utf16(&cur)
                    && let Some(found) = find_drive_exe_substring(&s, &suffix_lower)
                {
                    return Some(PathBuf::from(found));
                }
                cur.clear();
            }
        }
    }

    let ascii: String = bytes
        .iter()
        .map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '\0' })
        .collect();
    for seg in ascii.split('\0') {
        if let Some(found) = find_drive_exe_substring(seg, &suffix_lower) {
            return Some(PathBuf::from(found));
        }
    }
    None
}

#[cfg(any(windows, test))]
fn find_drive_exe_substring(s: &str, suffix_lower: &str) -> Option<String> {
    let lower = s.to_lowercase();
    let end_idx = lower.find(suffix_lower)? + suffix_lower.len();
    let prefix = &s[..end_idx];
    for (byte_idx, _) in prefix.char_indices() {
        let rest = &prefix[byte_idx..];
        let mut chars = rest.chars();
        if let (Some(d), Some(':'), Some('\\')) = (chars.next(), chars.next(), chars.next())
            && d.is_ascii_alphabetic()
        {
            return Some(rest.to_string());
        }
    }
    None
}

/// Launches `url` in the user's installed Turbo Browser (`turbo.exe`) with the sync extension
/// guaranteed active! If the user already installed `QuotaTray Turbo Sync` into their default Turbo
/// profile, opens directly in their main window; otherwise launches `turbo.exe` with QuotaTray's
/// persistent `turbo-sync-profile` + `--load-extension` so syncing works immediately with zero setup!
pub fn open_url_in_turbo(url: &str) -> Result<String, String> {
    let ext_dir = ensure_turbo_extension()?;

    if let Some(turbo_exe) = find_turbo_executable() {
        let mut cmd = Command::new(&turbo_exe);
        #[cfg(windows)]
        let use_main = is_extension_in_default_turbo_profile();
        #[cfg(not(windows))]
        let use_main = false;

        if !use_main {
            let profile_dir = turbo_sync_profile_dir();
            let _ = std::fs::create_dir_all(&profile_dir);
            cmd.arg(format!("--user-data-dir={}", profile_dir.display()))
                .arg(format!("--load-extension={}", ext_dir.display()))
                .arg("--no-first-run")
                .arg("--no-default-browser-check");
        }
        cmd.arg(url)
            .spawn()
            .map_err(|e| format!("拉起 Turbo 浏览器 ({}) 失败: {e}", turbo_exe.display()))?;
        return Ok(turbo_exe.display().to_string());
    }

    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开系统浏览器失败: {e}"))?;
        Ok("system-default".into())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败: {e}"))?;
        Ok("system-default".into())
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败: {e}"))?;
        Ok("system-default".into())
    }
}

/// Optional helper: opens `~/.quotatray/turbo-extension` & `chrome://extensions` in the user's main
/// Turbo Browser if they also want their main daily Turbo window to sync in the background.
pub fn open_turbo_extension_setup() -> Result<String, String> {
    let dir = ensure_turbo_extension()?;
    #[cfg(windows)]
    {
        let _ = Command::new("explorer.exe").arg(&dir).spawn();
        if let Some(turbo_exe) = find_turbo_executable() {
            let _ = Command::new(&turbo_exe).arg("chrome://extensions/").spawn();
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(&dir).spawn();
    }
    Ok(dir.display().to_string())
}

pub fn ensure_turbo_extension() -> Result<PathBuf, String> {
    let dir = extension_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("创建 Turbo 扩展目录 {} 失败: {e}", dir.display()))?;

    let manifest = r#"{
  "manifest_version": 3,
  "name": "QuotaTray Turbo Sync",
  "version": "1.1.2",
  "description": "将 Turbo 浏览器中已登录的 ChatGPT / Grok / Meta Muse / 阿里云百炼 / 火山方舟 Coding Plan 额度实时同步至本地 QuotaTray（100% 本地回环 127.0.0.1，零外传）。",
  "host_permissions": [
    "http://127.0.0.1:19321/*",
    "https://chatgpt.com/*",
    "https://grok.com/*",
    "https://muse.ai/*",
    "https://app.muse.ai/*",
    "https://*.aliyun.com/*",
    "https://*.volcengine.com/*"
  ],
  "background": {
    "service_worker": "background.js"
  },
  "content_scripts": [
    {
      "matches": [
        "https://chatgpt.com/*",
        "https://grok.com/*",
        "https://muse.ai/*",
        "https://app.muse.ai/*",
        "https://bailian.console.aliyun.com/*",
        "https://modelstudio.console.aliyun.com/*",
        "https://console.volcengine.com/*"
      ],
      "js": ["page_hook.js"],
      "run_at": "document_start",
      "world": "MAIN",
      "all_frames": true
    },
    {
      "matches": [
        "https://chatgpt.com/*",
        "https://grok.com/*",
        "https://muse.ai/*",
        "https://app.muse.ai/*",
        "https://bailian.console.aliyun.com/*",
        "https://modelstudio.console.aliyun.com/*",
        "https://console.volcengine.com/*"
      ],
      "js": ["content.js"],
      "run_at": "document_idle",
      "all_frames": true
    }
  ]
}
"#;

    let background_js = r#"chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (!msg || msg.type !== "QT_SYNC" || !msg.providerId || !msg.payload) {
    return false;
  }
  fetch("http://127.0.0.1:19321/api/web-quota", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ providerId: msg.providerId, payload: msg.payload })
  })
    .then((r) => r.json())
    .then((res) => sendResponse({ ok: Boolean(res && res.ok) }))
    .catch(() => sendResponse({ ok: false }));
  return true;
});
"#;

    // MAIN-world read-only observer: captures authentic console XHR / fetch JSON responses as the page loads
    let page_hook_js = r#"(() => {
  if (window.__qt_main_hooked) return;
  window.__qt_main_hooked = true;

  function emitJson(url, data) {
    if (!data || typeof data !== "object") return;
    try {
      window.postMessage({ __qt_main_json: true, url: String(url || ""), data }, "*");
    } catch (_) {}
  }

  const origFetch = window.fetch;
  if (typeof origFetch === "function") {
    window.fetch = async function(...args) {
      const resp = await origFetch.apply(this, args);
      try {
        const u = typeof args[0] === "string" ? args[0] : (args[0] && args[0].url) || "";
        const ct = resp.headers && resp.headers.get && (resp.headers.get("content-type") || "");
        if (ct.includes("json") || /usage|quota|seat|subscribe|coding|plan|limit|wham/i.test(u)) {
          resp.clone().json().then((d) => emitJson(u, d)).catch(() => {});
        }
      } catch (_) {}
      return resp;
    };
  }

  const origOpen = XMLHttpRequest.prototype.open;
  const origSend = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function(method, url, ...rest) {
    this.__qt_url = url;
    return origOpen.call(this, method, url, ...rest);
  };
  XMLHttpRequest.prototype.send = function(...args) {
    this.addEventListener("load", function() {
      try {
        const txt = typeof this.responseText === "string" ? this.responseText : "";
        if (txt && (txt[0] === "{" || txt[0] === "[") && txt.length < 600000) {
          if (/usage|quota|seat|subscribe|coding|plan|limit|afp|remain/i.test(String(this.__qt_url || "") + txt.slice(0, 4000))) {
            emitJson(this.__qt_url, JSON.parse(txt));
          }
        }
      } catch (_) {}
    });
    return origSend.apply(this, args);
  };
})();
"#;

    let content_js = r#"(() => {
  if (window.__qt_turbo_active) return;
  window.__qt_turbo_active = true;
  const isTop = window === window.top;
  let syncedOnce = false;

  function setStatusBadge(text, ok) {
    if (!isTop || !document.body) return;
    let el = document.getElementById("__qt_turbo_badge");
    if (!el) {
      el = document.createElement("div");
      el.id = "__qt_turbo_badge";
      document.body.appendChild(el);
    }
    el.textContent = text;
    el.style.cssText =
      "position:fixed;bottom:16px;right:16px;z-index:2147483647;color:#fff;padding:7px 13px;border-radius:999px;font:600 12px system-ui;box-shadow:0 6px 20px rgba(0,0,0,0.28);pointer-events:none;transition:all .25s ease;background:" +
      (ok ? "rgba(16,185,129,0.95)" : "rgba(30,41,59,0.92);border:1px solid rgba(255,255,255,0.16)");
  }

  function push(providerId, label, payload) {
    chrome.runtime.sendMessage({ type: "QT_SYNC", providerId, payload }, (res) => {
      if (res && res.ok) {
        syncedOnce = true;
        setStatusBadge("✓ QuotaTray 已同步 " + label + " 最新额度", true);
      }
    });
  }

  // Deep scan JSON objects captured from Alibaba Cloud Bailian or Volcengine Ark console XHR/fetch
  function deepExtractCodingPlan(obj, depth = 0) {
    if (!obj || typeof obj !== "object" || depth > 7) return null;
    // Direct Volcengine SeatUsage shape
    if (typeof obj.ShortTermUsage === "number" || typeof obj.WeeklyUsage === "number" || typeof obj.MonthlyUsage === "number") {
      return { Result: { Data: [obj] } };
    }
    // Direct Bailian / Generic bucket shape
    const has5h = obj.fiveHour || obj.five_hour || obj.rolling5h || obj.shortTerm || obj.short_term;
    const hasWk = obj.weekly || obj.week || obj.weeklyUsage;
    const hasMo = obj.monthly || obj.month || obj.monthlyUsage;
    if (has5h || hasWk || hasMo) {
      return obj;
    }
    // Array of cycle quota items (common in Bailian OneConsole & Volcengine AFP/Subscribe responses)
    if (Array.isArray(obj)) {
      const wins = [];
      for (const it of obj) {
        if (!it || typeof it !== "object") continue;
        const tag = String(it.period || it.cycle || it.window || it.type || it.name || it.label || it.timeUnit || "").toLowerCase();
        let slot = null;
        if (/5h|5_hour|five|300|18000|short|session|5\s*小时/.test(tag)) slot = { id: "5h", label: "5 小时窗口", secs: 18000 };
        else if (/week|7d|604800|周/.test(tag)) slot = { id: "weekly", label: "每周限额", secs: 604800 };
        else if (/month|30d|2592000|月/.test(tag)) slot = { id: "monthly", label: "每月限额", secs: 2592000 };
        if (!slot) continue;

        const pct = it.usedPercent ?? it.percentage ?? it.usageRate ?? it.usedRatio ?? it.rate;
        const used = it.used ?? it.usedCount ?? it.consumed ?? it.usage ?? it.currentValue;
        const limit = it.limit ?? it.total ?? it.quota ?? it.max ?? it.totalCount ?? it.capacity;
        const rem = it.remaining ?? it.remain ?? it.left ?? it.remainsCount;
        const reset = it.resetTime ?? it.resetsAt ?? it.nextResetTime ?? it.endTime ?? it.expireTime;

        if (typeof pct === "number" && Number.isFinite(pct)) {
          const normPct = pct <= 1 && pct > 0 && (limit == null || used != null && used < limit) ? pct * 100 : pct;
          wins.push({ id: slot.id, label: slot.label, usedPercent: normPct, windowSeconds: slot.secs, resetsAt: reset });
        } else if (limit != null && Number(limit) > 0 && (used != null || rem != null)) {
          const limN = Number(limit);
          const usedN = used != null ? Number(used) : Math.max(0, limN - Number(rem));
          wins.push({
            id: slot.id,
            label: slot.label,
            usedPercent: Math.min(100, Math.max(0, (usedN / limN) * 100)),
            windowSeconds: slot.secs,
            resetsAt: reset,
            detail: "已用 " + Math.round(usedN) + " / " + Math.round(limN)
          });
        }
      }
      if (wins.length > 0) return { windows: wins };
    }
    for (const k of Object.keys(obj)) {
      const found = deepExtractCodingPlan(obj[k], depth + 1);
      if (found) return found;
    }
    return null;
  }

  window.addEventListener("message", (ev) => {
    const d = ev.data;
    if (!d || !d.__qt_main_json || !d.data) return;
    const host = location.hostname;
    if (host.includes("chatgpt.com") && (d.data.rate_limit || d.data.credits)) {
      push("chatgpt-web", "ChatGPT & Dots", d.data);
    } else if (host.includes("volcengine.com")) {
      const extracted = deepExtractCodingPlan(d.data);
      if (extracted) push("volcengine-coding", "火山方舟 Coding Plan", extracted);
    } else if (host.includes("aliyun.com")) {
      const extracted = deepExtractCodingPlan(d.data);
      if (extracted) push("aliyun-coding", "阿里云 Coding Plan", extracted);
    }
  });

  // Multi-line & used/limit-aware DOM scanner for React / Ant Design / Arco Design console cards
  function scanMultiLineDom(defaultPlan, specs) {
    const text = document.body ? document.body.innerText : "";
    if (!text || text.length < 20) return null;
    const windows = [];

    for (const sp of specs) {
      const mHead = sp.headRe.exec(text);
      if (!mHead) continue;
      const snippet = text.slice(mHead.index, mHead.index + 160);

      // 1. Check `used / total` counts (e.g. "180 / 600" or "1,200 / 18,000")
      const mFrac = snippet.match(/([\d,]+(?:\.\d+)?)\s*\/\s*([\d,]+(?:\.\d+)?)/);
      if (mFrac) {
        const a = parseFloat(mFrac[1].replace(/,/g, ""));
        const b = parseFloat(mFrac[2].replace(/,/g, ""));
        // Avoid matching dates like 2026/12
        if (b > 0 && a <= b * 1.05 && !(a >= 2024 && a <= 2035 && b <= 12)) {
          const isRem = /剩余|可用|remaining|left/i.test(snippet.slice(0, mFrac.index));
          const usedN = isRem ? Math.max(0, b - a) : a;
          windows.push({
            id: sp.id,
            label: sp.label,
            usedPercent: Math.min(100, Math.max(0, (usedN / b) * 100)),
            windowSeconds: sp.secs,
            detail: "剩余 " + Math.max(0, Math.round(b - usedN)) + " / " + Math.round(b)
          });
          continue;
        }
      }

      // 2. Check multi-line percentage (e.g. "近 5 小时\n已用 24.5%" or "82% left")
      const mPct = snippet.match(/(\d{1,3}(?:\.\d+)?)\s*%/);
      if (mPct) {
        const v = parseFloat(mPct[1]);
        if (v >= 0 && v <= 100) {
          const ctxStr = snippet.slice(Math.max(0, mPct.index - 18), mPct.index + mPct[0].length + 18);
          const isRem = sp.defaultRemaining
            ? !/used|已用|已使用|消耗/i.test(ctxStr)
            : /left|remaining|剩余|可用/i.test(ctxStr);
          const used = isRem ? Math.max(0, 100 - v) : v;
          windows.push({ id: sp.id, label: sp.label, usedPercent: used, windowSeconds: sp.secs });
        }
      }
    }
    return windows.length > 0 ? { plan: defaultPlan, windows } : null;
  }

  async function syncHost() {
    const host = location.hostname;
    if (!syncedOnce && isTop) {
      if (host.includes("aliyun.com") || host.includes("volcengine.com") || host.includes("chatgpt.com") || host.includes("grok.com") || host.includes("muse.ai")) {
        setStatusBadge("QuotaTray 正在等待读取页面额度（登录后进入用量页自动同步）…", false);
      }
    }
    try {
      if (host.includes("chatgpt.com")) {
        const sResp = await fetch("/api/auth/session", { credentials: "include" }).catch(() => null);
        if (sResp && sResp.ok) {
          const sess = await sResp.json().catch(() => null);
          if (sess && sess.accessToken) {
            const uResp = await fetch("/backend-api/wham/usage", {
              credentials: "include",
              headers: { Authorization: "Bearer " + sess.accessToken }
            }).catch(() => null);
            if (uResp && uResp.ok) {
              push("chatgpt-web", "ChatGPT & Dots", await uResp.json());
              return;
            }
          }
        }
        const dom = scanMultiLineDom("ChatGPT", [
          { id: "5h", label: "5 小时窗口", secs: 18000, defaultRemaining: true, headRe: /5[\s-]*(?:hour|小时|h\b)/i },
          { id: "weekly", label: "每周额度 (ChatGPT & Dots)", secs: 604800, defaultRemaining: true, headRe: /weekly|每周|周限/i }
        ]);
        if (dom) push("chatgpt-web", "ChatGPT & Dots", dom);
      } else if (host.includes("grok.com")) {
        const out = {};
        for (const [k, kind] of [["default", "DEFAULT"], ["reasoning", "REASONING"]]) {
          const r = await fetch("/rest/rate-limits", {
            method: "POST",
            credentials: "include",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ requestKind: kind, modelName: "grok-3" })
          }).catch(() => null);
          if (r && r.ok) {
            const d = await r.json().catch(() => null);
            if (d && typeof d.totalQueries === "number") out[k] = d;
          }
        }
        if (out.default || out.reasoning) {
          push("grok-web", "Grok / Grok Bot", out);
          return;
        }
        const dom = scanMultiLineDom("Grok", [
          { id: "weekly", label: "每周共享池 (Grok & Bot)", secs: 604800, defaultRemaining: false, headRe: /weekly|每周|usage/i }
        ]);
        if (dom) push("grok-web", "Grok / Grok Bot", dom);
      } else if (host.includes("muse.ai")) {
        for (const ep of ["/api/usage", "/api/v1/billing/usage", "/api/account/quota"]) {
          const r = await fetch(ep, { credentials: "include" }).catch(() => null);
          if (r && r.ok) {
            const j = await r.json().catch(() => null);
            if (j && typeof j === "object") {
              push("muse-web", "Meta Muse", j);
              return;
            }
          }
        }
      } else if (host.includes("aliyun.com")) {
        const dom = scanMultiLineDom("百炼 Coding Plan", [
          { id: "5h", label: "5 小时窗口", secs: 18000, defaultRemaining: false, headRe: /近?\s*5\s*小时|每\s*5\s*小时|5\s*h\b/i },
          { id: "weekly", label: "每周限额", secs: 604800, defaultRemaining: false, headRe: /每周|本周|周用量|周额度|周限额/i },
          { id: "monthly", label: "每月限额", secs: 2592000, defaultRemaining: false, headRe: /每月|本月|月用量|月额度|月限额/i }
        ]);
        if (dom) push("aliyun-coding", "阿里云 Coding Plan", dom);
      } else if (host.includes("volcengine.com")) {
        const dom = scanMultiLineDom("方舟 Coding Plan", [
          { id: "5h", label: "5 小时窗口", secs: 18000, defaultRemaining: false, headRe: /近?\s*5\s*小时|5\s*小时|5\s*h\b|短期用量|当前会话/i },
          { id: "weekly", label: "每周限额", secs: 604800, defaultRemaining: false, headRe: /每周|本周|周用量|周度|周额度|周限额/i },
          { id: "monthly", label: "每月限额", secs: 2592000, defaultRemaining: false, headRe: /每月|本月|月用量|月度|月额度|月限额/i }
        ]);
        if (dom) push("volcengine-coding", "火山方舟 Coding Plan", dom);
      }
    } catch (_) {}
  }

  for (const ms of [1200, 3200, 6500, 11000]) {
    setTimeout(syncHost, ms);
  }
  let mutTimer = null;
  if (typeof MutationObserver !== "undefined") {
    const obs = new MutationObserver(() => {
      if (mutTimer) return;
      mutTimer = setTimeout(() => {
        mutTimer = null;
        if (!syncedOnce) syncHost();
      }, 1500);
    });
    if (document.documentElement) {
      obs.observe(document.documentElement, { childList: true, subtree: true });
    }
  }
  setInterval(() => {
    if (document.visibilityState === "visible") syncHost();
  }, 18000);
})();
"#;

    atomic_write(&dir.join("manifest.json"), manifest)?;
    atomic_write(&dir.join("background.js"), background_js)?;
    atomic_write(&dir.join("page_hook.js"), page_hook_js)?;
    atomic_write(&dir.join("content.js"), content_js)?;
    Ok(dir)
}

/// Reads a complete HTTP/1.1 request (headers + full `Content-Length` body across fragmented TCP packets).
pub async fn read_full_http_request(stream: &mut TcpStream) -> Option<(String, String)> {
    let mut raw = Vec::with_capacity(4096);
    let mut chunk = [0u8; 8192];
    let mut header_end: Option<usize> = None;
    let mut expected_body_len: usize = 0;

    loop {
        let n = stream.read(&mut chunk).await.ok()?;
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&chunk[..n]);
        if raw.len() > 262_144 {
            return None;
        }
        if header_end.is_none()
            && let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n")
        {
            let h_end = pos + 4;
            header_end = Some(h_end);
            let head_str = String::from_utf8_lossy(&raw[..pos]);
            for line in head_str.lines() {
                let lower = line.to_ascii_lowercase();
                if let Some(rest) = lower.strip_prefix("content-length:") {
                    expected_body_len = rest.trim().parse::<usize>().unwrap_or(0);
                }
            }
        }
        if let Some(h_end) = header_end
            && raw.len() >= h_end + expected_body_len
        {
            break;
        }
    }

    let h_end = header_end?;
    let head = String::from_utf8_lossy(&raw[..h_end - 4]).to_string();
    let body_end = (h_end + expected_body_len).min(raw.len());
    let body = String::from_utf8_lossy(&raw[h_end..body_end]).to_string();
    Some((head, body))
}

/// Runs a lightweight async loopback HTTP receiver on `127.0.0.1:19321` to accept real-time quota
/// payloads pushed from Turbo Browser (`QuotaTray Turbo Sync` extension).
pub fn start_loopback_bridge(local_wake: Arc<Notify>) {
    let _ = ensure_turbo_extension();
    tauri::async_runtime::spawn(async move {
        let Ok(listener) = TcpListener::bind(("127.0.0.1", BRIDGE_PORT)).await else {
            return;
        };
        loop {
            let Ok((mut stream, _addr)) = listener.accept().await else {
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            };
            let wake = local_wake.clone();
            tauri::async_runtime::spawn(async move {
                let Ok(Some((head, body_part))) =
                    tokio::time::timeout(Duration::from_secs(4), read_full_http_request(&mut stream))
                        .await
                else {
                    return;
                };
                let first_line = head.lines().next().unwrap_or("");

                if first_line.starts_with("OPTIONS ") {
                    let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    let _ = stream.write_all(resp.as_bytes()).await;
                    return;
                }

                let mut ok = false;
                if first_line.starts_with("POST /api/web-quota")
                    && let Ok(val) = serde_json::from_str::<Value>(body_part.trim())
                    && let Some(pid) = val["providerId"].as_str()
                    && let Some(payload) = val.get("payload")
                    && let Some(entry) = web_agents::parse_incoming_web_payload(pid, payload, now_ms())
                    && web_agents::save_stored_entry(pid, entry).is_ok()
                {
                    ok = true;
                    wake.notify_one();
                }

                let body_json = if ok { r#"{"ok":true}"# } else { r#"{"ok":false}"# };
                let resp = format!(
                    "HTTP/1.1 {}\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    if ok { "200 OK" } else { "400 Bad Request" },
                    body_json.len(),
                    body_json
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_drive_exe_path_in_utf16_lnk_blob() {
        let dir = std::env::temp_dir().join(format!("qt-lnk-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let lnk = dir.join("Turbo.lnk");
        let mut fake = vec![0x4c, 0x00, 0x00, 0x00, 0x01, 0x14, 0x02, 0x00];
        for u in r"F:\程序\turbo\turbo.exe".encode_utf16() {
            fake.extend_from_slice(&u.to_le_bytes());
        }
        fake.extend_from_slice(&[0, 0]);
        std::fs::write(&lnk, &fake).unwrap();

        let extracted = extract_exe_from_lnk(&lnk, "turbo.exe").unwrap();
        assert_eq!(extracted, PathBuf::from(r"F:\程序\turbo\turbo.exe"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fragmented_tcp_http_request_reassembles_body_completely() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let client = tokio::spawn(async move {
                let mut s = TcpStream::connect(addr).await.unwrap();
                let body = r#"{"providerId":"volcengine-coding","payload":{"windows":[{"id":"5h","label":"5h","usedPercent":22.5}]}}"#;
                let head = format!(
                    "POST /api/web-quota HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n\r\n",
                    body.len()
                );
                // Send headers and body in two separate TCP writes!
                s.write_all(head.as_bytes()).await.unwrap();
                tokio::time::sleep(Duration::from_millis(15)).await;
                s.write_all(body.as_bytes()).await.unwrap();
            });
            let (mut srv, _) = listener.accept().await.unwrap();
            let (head, body) = read_full_http_request(&mut srv).await.unwrap();
            client.await.unwrap();
            assert!(head.starts_with("POST /api/web-quota"));
            let v: Value = serde_json::from_str(&body).unwrap();
            assert_eq!(v["providerId"], "volcengine-coding");
        });
    }
}
