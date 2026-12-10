//! Turbo Browser launcher, Manifest V3 companion sync extension generator, and
//! loopback quota bridge (`http://127.0.0.1:19321/api/web-quota`).
//!
//! Replaces Tauri's embedded `WebviewWindowBuilder::External` completely so QuotaTray NEVER spawns
//! an embedded WebView2 automated browser and NEVER blocks or deadlocks the Win32 UI thread.

use crate::config::{app_home_dir, atomic_write};
use crate::model::now_ms;
use crate::providers::web_agents;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Notify;

pub const BRIDGE_PORT: u16 = 19321;

pub fn extension_dir() -> PathBuf {
    app_home_dir().join("turbo-extension")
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
        // 1. Scan Start Menu `Turbo.lnk` binary shortcut for embedded `...\turbo.exe` target path (<0.3ms)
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

        // 2. Direct common installation paths across drives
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

/// Pure-Rust UTF-16LE / ASCII scanner that extracts `<Drive>:\...turbo.exe` from a Windows `.lnk` file.
#[cfg(any(windows, test))]
pub fn extract_exe_from_lnk(lnk_path: &Path, exe_suffix: &str) -> Option<PathBuf> {
    let bytes = std::fs::read(lnk_path).ok()?;
    let suffix_lower = exe_suffix.to_ascii_lowercase();

    // 1. Scan UTF-16LE strings inside ShellLink binary structure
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

    // 2. Fallback ASCII scan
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
    // Find `<Letter>:\` start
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

/// Launches `url` directly in the user's installed Turbo Browser (`turbo.exe`), falling back to the
/// OS default browser if Turbo Browser is not installed. Never blocks and never uses WebView2.
pub fn open_url_in_turbo(url: &str) -> Result<String, String> {
    let _ = ensure_turbo_extension();

    if let Some(turbo_exe) = find_turbo_executable() {
        Command::new(&turbo_exe)
            .arg(url)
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

/// Opens `~/.quotatray/turbo-extension` in File Explorer so the user can drop it onto `chrome://extensions`
/// inside Turbo Browser once for automatic zero-click quota syncing.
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
  "version": "1.1.0",
  "description": "将 Turbo 浏览器中已登录的 ChatGPT / Grok / Meta Muse / 阿里云百炼 / 火山方舟 Coding Plan 额度实时同步至本地 QuotaTray（100% 本地回环 127.0.0.1，零外传）。",
  "host_permissions": [
    "http://127.0.0.1:19321/*",
    "https://chatgpt.com/*",
    "https://grok.com/*",
    "https://muse.ai/*",
    "https://app.muse.ai/*",
    "https://bailian.console.aliyun.com/*",
    "https://console.volcengine.com/*"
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
        "https://console.volcengine.com/*"
      ],
      "js": ["content.js"],
      "run_at": "document_idle"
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

    let content_js = r#"(() => {
  if (window.__qt_turbo_active) return;
  window.__qt_turbo_active = true;
  let toasted = false;

  function showToast(label) {
    if (toasted || document.getElementById("__qt_turbo_toast")) return;
    toasted = true;
    const d = document.createElement("div");
    d.id = "__qt_turbo_toast";
    d.textContent = "✓ QuotaTray 已从 Turbo 同步 " + label + " 额度";
    d.style.cssText = "position:fixed;bottom:16px;right:16px;z-index:2147483647;background:rgba(16,185,129,0.94);color:#fff;padding:7px 13px;border-radius:999px;font:600 12px system-ui;box-shadow:0 6px 20px rgba(0,0,0,0.25);pointer-events:none;";
    document.body.appendChild(d);
    setTimeout(() => d.remove(), 3600);
  }

  function push(providerId, label, payload) {
    chrome.runtime.sendMessage({ type: "QT_SYNC", providerId, payload }, (res) => {
      if (res && res.ok) showToast(label);
    });
  }

  function scanPercentagesFromDom(defaultPlan, patterns) {
    const text = document.body ? document.body.innerText : "";
    const windows = [];
    for (const pat of patterns) {
      const m = text.match(pat.re);
      if (m) {
        const val = parseFloat(m[1]);
        if (!Number.isNaN(val)) {
          const used = pat.isRemaining ? Math.max(0, 100 - val) : Math.min(100, val);
          windows.push({ id: pat.id, label: pat.label, usedPercent: used, windowSeconds: pat.secs });
        }
      }
    }
    return windows.length > 0 ? { plan: defaultPlan, windows } : null;
  }

  async function syncHost() {
    const host = location.hostname;
    try {
      if (host.includes("chatgpt.com")) {
        const sResp = await fetch("/api/auth/session", { credentials: "include" });
        if (sResp.ok) {
          const sess = await sResp.json();
          if (sess && sess.accessToken) {
            const uResp = await fetch("/backend-api/wham/usage", {
              credentials: "include",
              headers: { Authorization: "Bearer " + sess.accessToken }
            });
            if (uResp.ok) {
              push("chatgpt-web", "ChatGPT & Dots", await uResp.json());
              return;
            }
          }
        }
        const dom = scanPercentagesFromDom("ChatGPT", [
          { id: "5h", label: "5 小时窗口", secs: 18000, isRemaining: true, re: /5\s*(?:hour|小时)[^\n%]{0,40}?(\d{1,3})\s*%\s*(?:left|remaining|剩余)/i },
          { id: "weekly", label: "每周额度 (ChatGPT & Dots)", secs: 604800, isRemaining: true, re: /(?:weekly|每周|周限)[^\n%]{0,40}?(\d{1,3})\s*%\s*(?:left|remaining|剩余)/i }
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
        const txt = document.body ? document.body.innerText : "";
        const mWk = txt.match(/(?:weekly|每周)[^\n%]{0,45}?(\d{1,3}(?:\.\d+)?)\s*%/i);
        if (mWk) {
          const v = parseFloat(mWk[1]);
          out.weeklyUsedPercent = /left|remaining|剩余/i.test(mWk[0]) ? Math.max(0, 100 - v) : v;
        }
        if (out.default || out.reasoning || out.weeklyUsedPercent != null) {
          push("grok-web", "Grok / Grok Bot", out);
        }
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
      } else if (host.includes("bailian.console.aliyun.com")) {
        const dom = scanPercentagesFromDom("百炼 Coding Plan", [
          { id: "5h", label: "5 小时窗口", secs: 18000, isRemaining: false, re: /(?:5\s*小时|5h)[^\n%]{0,50}?(\d{1,3}(?:\.\d+)?)\s*%/i },
          { id: "weekly", label: "每周限额", secs: 604800, isRemaining: false, re: /(?:每周|周额度|周限)[^\n%]{0,50}?(\d{1,3}(?:\.\d+)?)\s*%/i },
          { id: "monthly", label: "每月限额", secs: 2592000, isRemaining: false, re: /(?:每月|月度|月限)[^\n%]{0,50}?(\d{1,3}(?:\.\d+)?)\s*%/i }
        ]);
        if (dom) push("aliyun-coding", "阿里云 Coding Plan", dom);
      } else if (host.includes("console.volcengine.com")) {
        const dom = scanPercentagesFromDom("方舟 Coding Plan", [
          { id: "5h", label: "5 小时窗口", secs: 18000, isRemaining: false, re: /(?:5\s*小时|短期|会话)[^\n%]{0,50}?(\d{1,3}(?:\.\d+)?)\s*%/i },
          { id: "weekly", label: "每周限额", secs: 604800, isRemaining: false, re: /(?:每周|周度|周限)[^\n%]{0,50}?(\d{1,3}(?:\.\d+)?)\s*%/i },
          { id: "monthly", label: "每月限额", secs: 2592000, isRemaining: false, re: /(?:每月|月度|月限)[^\n%]{0,50}?(\d{1,3}(?:\.\d+)?)\s*%/i }
        ]);
        if (dom) push("volcengine-coding", "火山方舟 Coding Plan", dom);
      }
    } catch (_) {}
  }

  setTimeout(syncHost, 1600);
  setInterval(() => {
    if (document.visibilityState === "visible") syncHost();
  }, 45000);
})();
"#;

    atomic_write(&dir.join("manifest.json"), manifest)?;
    atomic_write(&dir.join("background.js"), background_js)?;
    atomic_write(&dir.join("content.js"), content_js)?;
    Ok(dir)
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
                let mut buf = vec![0u8; 65_536];
                let Ok(Ok(n)) =
                    tokio::time::timeout(Duration::from_secs(3), stream.read(&mut buf)).await
                else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req_str = String::from_utf8_lossy(&buf[..n]);
                let first_line = req_str.lines().next().unwrap_or("");

                if first_line.starts_with("OPTIONS ") {
                    let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    let _ = stream.write_all(resp.as_bytes()).await;
                    return;
                }

                let mut ok = false;
                if first_line.starts_with("POST /api/web-quota")
                    && let Some((_, body_part)) = req_str.split_once("\r\n\r\n")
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
}
