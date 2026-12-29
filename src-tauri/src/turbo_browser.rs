//! Turbo Browser zero-window background credential reader (CDP headless mirror) +
//! live Manifest V3 companion sync extension & loopback bridge (`127.0.0.1:19321`).
//!
//! Core Design ("我有现成的登录凭证网页，为什么不调取，要开新网页"):
//! 1. **Zero-Window Silent Sync (`sync_headless_from_existing_turbo`)**:
//!    Snapshots ONLY `Local State` + `Default\Network\Cookies` from the user's already-running
//!    Turbo Browser (`%LOCALAPPDATA%\Turbo\User Data`, using direct copy or Win32 `Win32_ShadowCopy`
//!    when locked by running `turbo.exe`), launches an invisible `--headless=new` `turbo.exe` worker
//!    (`CREATE_NO_WINDOW`, zero taskbar or screen popups), evaluates the authenticated quota APIs /
//!    DOM over loopback CDP WebSocket (`127.0.0.1`), saves all quotas to `web-quotas.json`, and
//!    cleans up the temporary mirror directory immediately.
//! 2. **Optional Interactive Login (`open_url_in_turbo`)**:
//!    Only called when the user explicitly clicks "去浏览器登录 ↗" for an account that has no active
//!    session yet, configuring `restore_on_startup: 1` so even session-only cookies (like Alibaba Cloud)
//!    persist to disk for future zero-window silent refreshes.

use crate::config::{app_home_dir, atomic_write};
use crate::model::now_ms;
use crate::providers::web_agents;
use serde_json::Value;
#[cfg(any(windows, test))]
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

pub const BRIDGE_PORT: u16 = 19321;
#[cfg(windows)]
static HEADLESS_SYNC_RUNNING: AtomicBool = AtomicBool::new(false);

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

#[cfg(windows)]
struct BrowserProfileCandidate {
    label: &'static str,
    exe: PathBuf,
    user_data: PathBuf,
    profile_subdir: String,
    mtime: std::time::SystemTime,
}

#[cfg(windows)]
fn cookie_domain_needle_for(provider_id: &str) -> Option<&'static [u8]> {
    match provider_id {
        "chatgpt-web" => Some(b"chatgpt.com"),
        "claude-web" => Some(b"claude.ai"),
        "grok-web" => Some(b"grok.com"),
        "muse-web" => Some(b"muse.ai"),
        "aliyun-coding" => Some(b"aliyun.com"),
        "volcengine-coding" => Some(b"volcengine.com"),
        "vercel-web" => Some(b"vercel.com"),
        _ => None,
    }
}

#[cfg(windows)]
fn read_file_shared_windows(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::os::windows::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0x0000_0001 | 0x0000_0002 | 0x0000_0004)
        .open(path)
        .ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// Discovers all installed Chromium-based browsers (`Turbo`, `ego-browser`, `Chrome`, `Edge`)
/// and orders their profiles by `Default\Network\Cookies` freshness (most recently active first!).
#[cfg(windows)]
fn discover_chromium_profiles() -> Vec<BrowserProfileCandidate> {
    let mut list: Vec<BrowserProfileCandidate> = Vec::new();
    let mut push_if_valid = |label: &'static str, exe: PathBuf, user_data: PathBuf| {
        if !exe.is_file() || !user_data.join("Local State").is_file() {
            return;
        }
        let mut subdirs = vec!["Default".to_string()];
        for idx in 1..=6 {
            subdirs.push(format!("Profile {idx}"));
        }
        for sub in subdirs {
            let ck = user_data.join(&sub).join("Network").join("Cookies");
            let Ok(meta) = std::fs::metadata(&ck) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            list.push(BrowserProfileCandidate {
                label,
                exe: exe.clone(),
                user_data: user_data.clone(),
                profile_subdir: sub,
                mtime,
            });
        }
    };

    if let Some(turbo_exe) = find_turbo_executable() {
        if let Some(main_ud) = default_turbo_user_data_dir() {
            push_if_valid("Turbo", turbo_exe.clone(), main_ud);
        }
        push_if_valid("Turbo", turbo_exe, turbo_sync_profile_dir());
    }

    if let Some(local) = dirs::data_local_dir() {
        // ego-browser (ego lite)
        let ego_exe = local.join("Citro Labs").join("ego").join("Application").join("ego.exe");
        let ego_ud = local.join("Citro Labs").join("ego").join("User Data");
        push_if_valid("ego", ego_exe, ego_ud);

        // Google Chrome
        let chrome_ud = local.join("Google").join("Chrome").join("User Data");
        for c_exe in [
            PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            PathBuf::from(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe"),
            local.join("Google").join("Chrome").join("Application").join("chrome.exe"),
        ] {
            if c_exe.is_file() {
                push_if_valid("Chrome", c_exe, chrome_ud);
                break;
            }
        }

        // Microsoft Edge
        let edge_ud = local.join("Microsoft").join("Edge").join("User Data");
        for e_exe in [
            PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
            PathBuf::from(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
            local.join("Microsoft").join("Edge").join("Application").join("msedge.exe"),
        ] {
            if e_exe.is_file() {
                push_if_valid("Edge", e_exe, edge_ud);
                break;
            }
        }
    }

    // Newest active cookie store first so whichever browser the user logged into most recently wins!
    list.sort_by_key(|a| std::cmp::Reverse(a.mtime));
    list
}

/// Read-only (<30ms) smart scan of all AI IDEs, CLIs, and logged-in web Coding Plan cookies on this machine.
pub fn scan_local_ai_environment() -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut add = |id: &str| {
        if !found.iter().any(|x| x == id) {
            found.push(id.to_string());
        }
    };

    if let Some(home) = dirs::home_dir() {
        if !crate::providers::antigravity::candidate_snapshot_paths(&home).is_empty()
            || home.join(".gemini").join("antigravity").exists()
        {
            add("antigravity");
        }
        if home.join(".claude").exists() || home.join(".claude.json").exists() {
            add("claude");
        }
        if home.join(".codex").exists() {
            add("codex");
        }
        if home.join(".gemini").join("oauth_creds.json").exists()
            || home.join(".gemini").join("settings.json").exists()
        {
            add("gemini");
        }
        if home.join(".kimi").exists() {
            add("kimi-code");
        }
        if home.join(".qoder-cn").exists() || home.join(".qoder").exists() {
            add("qoder");
        }
        if home.join(".zcode").exists() {
            add("zcode");
        }
        if home.join(".cursor").exists() {
            add("cursor");
        }
        if home.join(".codeium").join("windsurf").exists() {
            add("windsurf");
        }
    }

    if let Some(cfg_dir) = dirs::config_dir() {
        if cfg_dir.join("Cursor").exists() {
            add("cursor");
        }
        if cfg_dir.join("Windsurf").exists() {
            add("windsurf");
        }
        if cfg_dir.join("Trae CN").exists() || cfg_dir.join("Trae").exists() {
            add("trae");
        }
        if cfg_dir.join("WorkBuddy").exists() || cfg_dir.join("CodeBuddy").exists() {
            add("codebuddy");
        }
        if cfg_dir.join("GitHub CLI").join("hosts.yml").exists() {
            add("copilot");
        }
    }

    if let Some(local) = dirs::data_local_dir()
        && local.join("github-copilot").exists()
    {
        add("copilot");
    }

    #[cfg(windows)]
    if Path::new(r"E:\workbuddy").exists() {
        add("codebuddy");
    }

    for k in web_agents::load_all_stored().keys() {
        add(k);
    }

    for wsl_home in crate::wsl::discover_wsl_homes() {
        for tool in wsl_home.detected_tools {
            add(&tool);
        }
    }

    #[cfg(windows)]
    {
        let web_ids = [
            "chatgpt-web",
            "claude-web",
            "grok-web",
            "muse-web",
            "aliyun-coding",
            "volcengine-coding",
            "vercel-web",
        ];
        for prof in discover_chromium_profiles() {
            let ck_path = prof
                .user_data
                .join(&prof.profile_subdir)
                .join("Network")
                .join("Cookies");
            if let Some(bytes) = read_file_shared_windows(&ck_path) {
                for wid in web_ids {
                    if let Some(needle) = cookie_domain_needle_for(wid)
                        && bytes.windows(needle.len()).any(|w| w == needle)
                    {
                        add(wid);
                    }
                }
            }
        }
    }

    if found.is_empty() {
        found.push("antigravity".to_string());
    }
    found
}

#[cfg(windows)]
fn default_turbo_user_data_dir() -> Option<PathBuf> {
    let p = dirs::data_local_dir()?.join("Turbo").join("User Data");
    p.join("Local State").is_file().then_some(p)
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

/// Snapshots `Local State` + `Default\Network\Cookies` from the user's main Turbo Browser profile
/// into `dest_mirror` without opening any visible window or disturbing the running browser.
#[cfg(windows)]
fn snapshot_turbo_cookies_to_mirror(
    source_ud: &Path,
    profile_subdir: &str,
    dest_mirror: &Path,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    let _ = std::fs::remove_dir_all(dest_mirror);
    let dest_net = dest_mirror.join("Default").join("Network");
    std::fs::create_dir_all(&dest_net)
        .map_err(|e| format!("创建临时会话镜像目录失败: {e}"))?;

    let src_ls = source_ud.join("Local State");
    let dst_ls = dest_mirror.join("Local State");
    std::fs::copy(&src_ls, &dst_ls).map_err(|e| format!("复制 Local State 失败: {e}"))?;

    let src_ck = source_ud.join(profile_subdir).join("Network").join("Cookies");
    let dst_ck = dest_net.join("Cookies");

    // 1. Fast path (<2ms): direct copy if Turbo Browser is currently closed
    if std::fs::copy(&src_ck, &dst_ck).is_ok() {
        return Ok(());
    }

    // 1b. Shared-read handle path (<3ms, zero elevation): works when running Chromium opens Cookies with shared read/write/delete
    {
        use std::os::windows::fs::OpenOptionsExt;
        if let Ok(mut reader) = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0x0000_0001 | 0x0000_0002 | 0x0000_0004) // FILE_SHARE_READ | WRITE | DELETE
            .open(&src_ck)
            && let Ok(mut writer) = std::fs::File::create(&dst_ck)
            && std::io::copy(&mut reader, &mut writer).is_ok()
            && dst_ck.metadata().map(|m| m.len() > 0).unwrap_or(false)
        {
            return Ok(());
        }
    }

    // 2. Live running Turbo Browser path: read-only Win32_ShadowCopy snapshot of `Network\Cookies`
    let src_str = src_ck.display().to_string();
    let Some((drive_colon, rel_after_colon)) = src_str.split_once(":\\") else {
        return Err("Cookies 路径缺少盘符".into());
    };
    let volume = format!("{drive_colon}:\\");
    let dst_str = dst_ck.display().to_string();

    let ps_script = format!(
        "$ErrorActionPreference='Stop'; \
         $sc = Invoke-CimMethod -ClassName Win32_ShadowCopy -MethodName Create -Arguments @{{ Volume = '{volume}'; Context = 'ClientAccessible' }}; \
         $obj = Get-CimInstance Win32_ShadowCopy | Where-Object {{ $_.ID -eq $sc.ShadowID }}; \
         try {{ \
           $dev = $obj.DeviceObject; \
           cmd /c \"copy /Y `\"$dev\\{rel_after_colon}`\" `\"{dst_str}`\" >nul\"; \
         }} finally {{ \
           if ($obj) {{ Remove-CimInstance -InputObject $obj -ErrorAction SilentlyContinue }} \
         }}"
    );

    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| format!("后台读取运行中 Turbo 凭证失败: {e}"))?;

    if !out.status.success() || !dst_ck.is_file() {
        return Err("无法读取运行中 Turbo 浏览器的 Cookies 快照".into());
    }
    Ok(())
}

/// Minimal RFC 6455 loopback WebSocket client for evaluating 1 JS expression on a headless CDP tab.
#[cfg(windows)]
async fn cdp_eval_expression(ws_url: &str, js_expr: &str) -> Option<String> {
    use serde_json::json;
    let rest = ws_url.strip_prefix("ws://")?;
    let (host_port, path) = rest.split_once('/')?;
    let mut stream = tokio::time::timeout(Duration::from_secs(3), TcpStream::connect(host_port))
        .await
        .ok()?
        .ok()?;

    let handshake = format!(
        "GET /{path} HTTP/1.1\r\nHost: {host_port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    stream.write_all(handshake.as_bytes()).await.ok()?;

    let mut buf = Vec::with_capacity(8192);
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        let n = tokio::time::timeout(Duration::from_secs(3), stream.read(&mut tmp))
            .await
            .ok()?
            .ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };
    let mut rem = buf.split_off(header_end);

    let req_json = serde_json::to_string(&json!({
        "id": 1,
        "method": "Runtime.evaluate",
        "params": {
            "expression": js_expr,
            "returnByValue": true,
            "awaitPromise": true
        }
    }))
    .ok()?;
    let payload = req_json.as_bytes();
    let mask = [0x37u8, 0xfa, 0x21, 0x3d];
    let mut frame = Vec::with_capacity(payload.len() + 14);
    frame.push(0x81); // FIN + Text
    if payload.len() < 126 {
        frame.push(0x80 | (payload.len() as u8));
    } else if payload.len() <= 65535 {
        frame.push(0x80 | 126);
        frame.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        frame.push(0x80 | 127);
        frame.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    }
    frame.extend_from_slice(&mask);
    for (i, b) in payload.iter().enumerate() {
        frame.push(b ^ mask[i & 3]);
    }
    stream.write_all(&frame).await.ok()?;

    async fn ensure_bytes(
        stream: &mut TcpStream,
        rem: &mut Vec<u8>,
        need: usize,
    ) -> Option<Vec<u8>> {
        let mut chunk = [0u8; 16384];
        while rem.len() < need {
            let n = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut chunk))
                .await
                .ok()?
                .ok()?;
            if n == 0 {
                return None;
            }
            rem.extend_from_slice(&chunk[..n]);
        }
        let tail = rem.split_off(need);
        let out = std::mem::replace(rem, tail);
        Some(out)
    }

    loop {
        let hdr = ensure_bytes(&mut stream, &mut rem, 2).await?;
        let opcode = hdr[0] & 0x0f;
        let masked = (hdr[1] & 0x80) != 0;
        let mut len = (hdr[1] & 0x7f) as usize;
        if len == 126 {
            let ext = ensure_bytes(&mut stream, &mut rem, 2).await?;
            len = u16::from_be_bytes([ext[0], ext[1]]) as usize;
        } else if len == 127 {
            let ext = ensure_bytes(&mut stream, &mut rem, 8).await?;
            len = u64::from_be_bytes([
                ext[0], ext[1], ext[2], ext[3], ext[4], ext[5], ext[6], ext[7],
            ]) as usize;
        }
        if len > 2_000_000 {
            return None;
        }
        let mask_key = if masked {
            let mk = ensure_bytes(&mut stream, &mut rem, 4).await?;
            Some([mk[0], mk[1], mk[2], mk[3]])
        } else {
            None
        };
        let mut data = ensure_bytes(&mut stream, &mut rem, len).await?;
        if let Some(mk) = mask_key {
            for (i, b) in data.iter_mut().enumerate() {
                *b ^= mk[i & 3];
            }
        }
        if opcode == 0x01
            && let Ok(msg) = serde_json::from_slice::<Value>(&data)
            && msg.get("id").and_then(Value::as_i64) == Some(1)
        {
            return msg
                .pointer("/result/result/value")
                .and_then(Value::as_str)
                .map(str::to_string);
        }
        if opcode == 0x08 {
            return None;
        }
    }
}

/// Silently pulls quotas for `target_ids` directly from the user's EXISTING Turbo Browser cookies
/// using an invisible `--headless=new` worker (`0` windows opened on the user's desktop!).
pub async fn sync_headless_from_existing_turbo(
    http: &reqwest::Client,
    target_ids: &[String],
    local_wake: &Arc<Notify>,
) -> Result<usize, String> {
    #[cfg(not(windows))]
    {
        let _ = (http, target_ids, local_wake);
        Ok(0)
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        let web_targets: Vec<String> = target_ids
            .iter()
            .filter(|id| {
                matches!(
                    id.as_str(),
                    "chatgpt-web"
                        | "claude-web"
                        | "grok-web"
                        | "muse-web"
                        | "aliyun-coding"
                        | "volcengine-coding"
                        | "vercel-web"
                )
            })
            .cloned()
            .collect();
        if web_targets.is_empty() {
            return Ok(0);
        }

        if HEADLESS_SYNC_RUNNING.swap(true, Ordering::SeqCst) {
            return Ok(0);
        }
        struct ResetGuard;
        impl Drop for ResetGuard {
            fn drop(&mut self) {
                HEADLESS_SYNC_RUNNING.store(false, Ordering::SeqCst);
            }
        }
        let _guard = ResetGuard;

        let candidates = discover_chromium_profiles();
        if candidates.is_empty() {
            return Err("未找到本机可用的 Chromium 浏览器用户凭证目录 (Turbo / ego / Edge / Chrome)".into());
        }

        let mut total_synced = 0usize;
        let mut remaining_targets = web_targets;
        // Dedicated direct loopback client so system/global HTTP proxies (e.g. 127.0.0.1:7899) NEVER intercept 127.0.0.1 CDP control requests!
        let loopback_http = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap_or_else(|_| http.clone());

        for (prof_idx, cand) in candidates.into_iter().enumerate() {
            if remaining_targets.is_empty() {
                break;
            }
            let mirror_dir = std::env::temp_dir().join(format!(
                "qt-browser-headless-{}-{prof_idx}",
                std::process::id()
            ));
            let src_ud_clone = cand.user_data.clone();
            let sub_clone = cand.profile_subdir.clone();
            let mirror_clone = mirror_dir.clone();
            let snap_res = tauri::async_runtime::spawn_blocking(move || {
                snapshot_turbo_cookies_to_mirror(&src_ud_clone, &sub_clone, &mirror_clone)
            })
            .await
            .map_err(|e| e.to_string())?;

            if snap_res.is_err() {
                let _ = std::fs::remove_dir_all(&mirror_dir);
                continue;
            }

            // Pre-filter `remaining_targets` against plaintext `host_key` domains inside the mirrored `Cookies`
            // SQLite file (<2ms), skipping headless browser startup completely if this browser has 0 matching logins!
            let mirrored_ck = mirror_dir.join("Default").join("Network").join("Cookies");
            let profile_targets: Vec<String> = if let Ok(ck_bytes) = std::fs::read(&mirrored_ck) {
                remaining_targets
                    .iter()
                    .filter(|pid| {
                        cookie_domain_needle_for(pid)
                            .is_none_or(|needle| ck_bytes.windows(needle.len()).any(|w| w == needle))
                    })
                    .cloned()
                    .collect()
            } else {
                remaining_targets.clone()
            };

            if profile_targets.is_empty() {
                let _ = std::fs::remove_dir_all(&mirror_dir);
                continue;
            }

            // Pick a free ephemeral localhost port for headless CDP
            let cdp_port = std::net::TcpListener::bind("127.0.0.1:0")
                .and_then(|l| l.local_addr())
                .map(|a| a.port())
                .unwrap_or(19328);

            let child_opt = Command::new(&cand.exe)
                .arg("--headless=new")
                .arg("--disable-gpu")
                .arg("--no-first-run")
                .arg("--no-default-browser-check")
                .arg(format!("--remote-debugging-port={cdp_port}"))
                .arg("--remote-allow-origins=*")
                .arg(format!("--user-data-dir={}", mirror_dir.display()))
                .arg("about:blank")
                .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: 100% invisible!
                .spawn()
                .ok();

            let Some(mut child) = child_opt else {
                let _ = std::fs::remove_dir_all(&mirror_dir);
                continue;
            };

            // Wait up to 3.5s for headless CDP port to accept connections
            let mut ready = false;
            for _ in 0..14 {
                tokio::time::sleep(Duration::from_millis(250)).await;
                if loopback_http
                    .get(format!("http://127.0.0.1:{cdp_port}/json/version"))
                    .timeout(Duration::from_millis(600))
                    .send()
                    .await
                    .is_ok_and(|r| r.status().is_success())
                {
                    ready = true;
                    break;
                }
            }

            if ready {
                let mut opened: Vec<(String, String)> = Vec::new();
                for pid in &profile_targets {
                    if let Some((_, url)) = web_agents::headless_probe_url_for(pid)
                        && let Ok(resp) = loopback_http
                            .put(format!("http://127.0.0.1:{cdp_port}/json/new?{url}"))
                            .timeout(Duration::from_secs(4))
                            .send()
                            .await
                        && let Ok(tab_json) = resp.json::<Value>().await
                        && let Some(tab_id) = tab_json["id"].as_str()
                    {
                        opened.push((pid.clone(), tab_id.to_string()));
                    }
                }

                // Give SPA consoles (Volcengine Arco / Bailian / ChatGPT / Grok) 6.5s to render quota meters
                if !opened.is_empty() {
                    tokio::time::sleep(Duration::from_millis(6500)).await;
                }

                if let Ok(list_resp) = loopback_http
                    .get(format!("http://127.0.0.1:{cdp_port}/json"))
                    .timeout(Duration::from_secs(3))
                    .send()
                    .await
                    && let Ok(tabs) = list_resp.json::<Vec<Value>>().await
                {
                    let mut synced_here = Vec::new();
                    for (pid, tab_id) in opened {
                        let Some(ws_url) = tabs
                            .iter()
                            .find(|t| t["id"].as_str() == Some(tab_id.as_str()))
                            .and_then(|t| t["webSocketDebuggerUrl"].as_str())
                        else {
                            continue;
                        };
                        let expr = cdp_probe_expression_for(&pid);
                        if let Some(raw_json_str) = cdp_eval_expression(ws_url, expr).await
                            && let Ok(val) = serde_json::from_str::<Value>(&raw_json_str)
                            && let Some(mut entry) =
                                web_agents::parse_incoming_web_payload(&pid, &val, now_ms())
                        {
                            if cand.label != "Turbo" {
                                entry.source = entry.source.replace("Turbo ", &format!("{} ", cand.label));
                            }
                            if web_agents::save_stored_entry(&pid, entry).is_ok() {
                                total_synced += 1;
                                synced_here.push(pid);
                            }
                        }
                    }
                    remaining_targets.retain(|id| !synced_here.contains(id));
                }
            }

            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&mirror_dir);
        }

        if total_synced > 0 {
            local_wake.notify_one();
        }
        Ok(total_synced)
    }
}

#[cfg(windows)]
fn cdp_probe_expression_for(provider_id: &str) -> &'static str {
    match provider_id {
        "chatgpt-web" => r#"(async () => {
          try {
            const r = await fetch('/api/auth/session', { credentials: 'include' });
            if (r.ok) {
              const s = await r.json();
              if (s && s.accessToken) {
                const u = await fetch('/backend-api/wham/usage', {
                  credentials: 'include',
                  headers: { Authorization: 'Bearer ' + s.accessToken }
                });
                if (u.ok) return JSON.stringify(await u.json());
              }
            }
          } catch (_) {}
          return '';
        })()"#,
        "grok-web" => r#"(async () => {
          try {
            const out = {};
            for (const [k, kind] of [['default', 'DEFAULT'], ['reasoning', 'REASONING']]) {
              const r = await fetch('/rest/rate-limits', {
                method: 'POST',
                credentials: 'include',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ requestKind: kind, modelName: 'grok-3' })
              }).catch(() => null);
              if (r && r.ok) {
                const d = await r.json().catch(() => null);
                if (d && typeof d.totalQueries === 'number') out[k] = d;
              }
            }
            if (out.default || out.reasoning) return JSON.stringify(out);
          } catch (_) {}
          return '';
        })()"#,
        "muse-web" => r#"(async () => {
          for (const ep of ['/api/usage', '/api/v1/billing/usage', '/api/account/quota']) {
            try {
              const r = await fetch(ep, { credentials: 'include' });
              if (r.ok) return JSON.stringify(await r.json());
            } catch (_) {}
          }
          return JSON.stringify({ domText: document.body ? document.body.innerText.slice(0, 3500) : '' });
        })()"#,
        "claude-web" => r#"(async () => {
          try {
            const r = await fetch('/api/organizations', { credentials: 'include' });
            if (r.ok) {
              const orgs = await r.json();
              const id = Array.isArray(orgs) && orgs[0] && (orgs[0].uuid || orgs[0].id);
              if (id) {
                const u = await fetch('/api/organizations/' + id + '/usage', { credentials: 'include' }).catch(() => null);
                if (u && u.ok) return JSON.stringify(await u.json());
              }
            }
          } catch (_) {}
          return JSON.stringify({ url: location.href, domText: document.body ? document.body.innerText.slice(0, 12000) : '' });
        })()"#,
        "volcengine-coding" | "aliyun-coding" | "vercel-web" => {
            r#"(() => {
              let txt = document.body ? document.body.innerText : '';
              try {
                for (const f of document.querySelectorAll('iframe')) {
                  if (f.contentDocument && f.contentDocument.body) {
                    txt += '\n' + f.contentDocument.body.innerText;
                  }
                }
              } catch (_) {}
              return JSON.stringify({ url: location.href, domText: txt.slice(0, 20000) });
            })()"#
        }
        _ => "''",
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LoginBrowserOption {
    pub id: String,
    pub label: String,
    pub exe_path: Option<String>,
}

pub fn find_ego_executable() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(local) = dirs::data_local_dir() {
            let p = local
                .join("Citro Labs")
                .join("ego")
                .join("Application")
                .join("ego.exe");
            if p.is_file() {
                return Some(p);
            }
        }
        let fallback = PathBuf::from(r"C:\Program Files\Citro Labs\ego\Application\ego.exe");
        if fallback.is_file() {
            return Some(fallback);
        }
    }
    None
}

pub fn find_chrome_executable() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let mut candidates = vec![
            PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            PathBuf::from(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe"),
        ];
        if let Some(local) = dirs::data_local_dir() {
            candidates.push(
                local
                    .join("Google")
                    .join("Chrome")
                    .join("Application")
                    .join("chrome.exe"),
            );
        }
        candidates.into_iter().find(|p| p.is_file())
    }
    #[cfg(target_os = "macos")]
    {
        let p = PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome");
        p.is_file().then_some(p)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

pub fn find_edge_executable() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let mut candidates = vec![
            PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
            PathBuf::from(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
        ];
        if let Some(local) = dirs::data_local_dir() {
            candidates.push(
                local
                    .join("Microsoft")
                    .join("Edge")
                    .join("Application")
                    .join("msedge.exe"),
            );
        }
        candidates.into_iter().find(|p| p.is_file())
    }
    #[cfg(target_os = "macos")]
    {
        let p = PathBuf::from("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge");
        p.is_file().then_some(p)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

/// Lists browsers actually installed on this machine so the user can choose which one opens login pages.
/// `ego` is placed first when installed because it keeps a clean shared user profile.
pub fn list_available_login_browsers() -> Vec<LoginBrowserOption> {
    let mut out = Vec::new();
    if let Some(p) = find_ego_executable() {
        out.push(LoginBrowserOption {
            id: "ego".into(),
            label: "ego 浏览器".into(),
            exe_path: Some(p.display().to_string()),
        });
    }
    if let Some(p) = find_turbo_executable() {
        out.push(LoginBrowserOption {
            id: "turbo".into(),
            label: "Turbo 浏览器".into(),
            exe_path: Some(p.display().to_string()),
        });
    }
    if let Some(p) = find_chrome_executable() {
        out.push(LoginBrowserOption {
            id: "chrome".into(),
            label: "Google Chrome".into(),
            exe_path: Some(p.display().to_string()),
        });
    }
    if let Some(p) = find_edge_executable() {
        out.push(LoginBrowserOption {
            id: "edge".into(),
            label: "Microsoft Edge".into(),
            exe_path: Some(p.display().to_string()),
        });
    }
    out.push(LoginBrowserOption {
        id: "system".into(),
        label: "系统默认浏览器".into(),
        exe_path: None,
    });
    out
}

/// Opens `url` directly inside the user-selected browser's **main window / default profile**
/// (zero isolated `--user-data-dir`, zero forced extension loading).
pub fn open_url_in_browser(url: &str, browser_id: &str) -> Result<String, String> {
    let id = browser_id.trim().to_ascii_lowercase();
    let exe_opt: Option<PathBuf> = match id.as_str() {
        "ego" => Some(
            find_ego_executable()
                .ok_or_else(|| "未检测到本机 ego 浏览器安装路径".to_string())?,
        ),
        "turbo" => Some(
            find_turbo_executable()
                .ok_or_else(|| "未检测到本机 Turbo 浏览器安装路径".to_string())?,
        ),
        "chrome" => Some(
            find_chrome_executable()
                .ok_or_else(|| "未检测到本机 Google Chrome 安装路径".to_string())?,
        ),
        "edge" => Some(
            find_edge_executable()
                .ok_or_else(|| "未检测到本机 Microsoft Edge 安装路径".to_string())?,
        ),
        "system" => None,
        other => return Err(format!("未知的浏览器选项: {other}")),
    };

    if let Some(exe) = exe_opt {
        Command::new(&exe)
            .arg(url)
            .spawn()
            .map_err(|e| format!("拉起浏览器 ({}) 失败: {e}", exe.display()))?;
        return Ok(exe.display().to_string());
    }

    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开系统默认浏览器失败: {e}"))?;
        Ok("system-default".into())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开系统默认浏览器失败: {e}"))?;
        Ok("system-default".into())
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开系统默认浏览器失败: {e}"))?;
        Ok("system-default".into())
    }
}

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
  "version": "1.1.3",
  "description": "将 Turbo 浏览器中已登录的 ChatGPT / Grok / Meta Muse / 阿里云百炼 / 火山方舟 Coding Plan 额度实时同步至本地 QuotaTray（100% 本地回环 127.0.0.1，零外传）。",
  "host_permissions": [
    "http://127.0.0.1:19321/*",
    "https://chatgpt.com/*",
    "https://claude.ai/*",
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
        "https://claude.ai/*",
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

    let content_js = r#"(() => {
  if (window.__qt_turbo_active) return;
  window.__qt_turbo_active = true;
  const isTop = window === window.top;
  let syncedOnce = false;

  function showSyncedToast(label) {
    if (!isTop || !document.body) return;
    let el = document.getElementById("__qt_turbo_badge");
    if (!el) {
      el = document.createElement("div");
      el.id = "__qt_turbo_badge";
      document.body.appendChild(el);
    }
    el.textContent = "✓ QuotaTray 已同步 " + label + " 最新额度";
    el.style.cssText = "position:fixed;bottom:16px;right:16px;z-index:2147483647;background:rgba(16,185,129,0.95);color:#fff;padding:7px 13px;border-radius:999px;font:600 12px system-ui;box-shadow:0 6px 20px rgba(0,0,0,0.28);pointer-events:none;";
  }

  function push(providerId, label, payload) {
    chrome.runtime.sendMessage({ type: "QT_SYNC", providerId, payload }, (res) => {
      if (res && res.ok) {
        syncedOnce = true;
        showSyncedToast(label);
      }
    });
  }

  async function syncHost() {
    const host = location.hostname;
    try {
      if (host.includes("volcengine.com")) {
        const domText = document.body ? document.body.innerText.slice(0, 20000) : "";
        if (domText.length > 40) push("volcengine-coding", "火山方舟 Coding Plan", { url: location.href, domText });
      } else if (host.includes("aliyun.com")) {
        const domText = document.body ? document.body.innerText.slice(0, 20000) : "";
        if (domText.length > 40) push("aliyun-coding", "阿里云百炼 Coding Plan", { url: location.href, domText });
      } else if (host.includes("vercel.com")) {
        const domText = document.body ? document.body.innerText.slice(0, 20000) : "";
        if (domText.length > 40) push("vercel-web", "Vercel", { url: location.href, domText });
      } else if (host.includes("claude.ai")) {
        const domText = document.body ? document.body.innerText.slice(0, 15000) : "";
        if (domText.length > 40) push("claude-web", "Claude Web", { url: location.href, domText });
      } else if (host.includes("chatgpt.com")) {
        const sResp = await fetch("/api/auth/session", { credentials: "include" }).catch(() => null);
        if (sResp && sResp.ok) {
          const sess = await sResp.json().catch(() => null);
          if (sess && sess.accessToken) {
            const uResp = await fetch("/backend-api/wham/usage", {
              credentials: "include",
              headers: { Authorization: "Bearer " + sess.accessToken }
            }).catch(() => null);
            if (uResp && uResp.ok) push("chatgpt-web", "ChatGPT & Dots", await uResp.json());
          }
        }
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
        if (out.default || out.reasoning) push("grok-web", "Grok / Grok Bot", out);
      } else if (host.includes("muse.ai")) {
        for (const ep of ["/api/usage", "/api/v1/billing/usage", "/api/account/quota"]) {
          const r = await fetch(ep, { credentials: "include" }).catch(() => null);
          if (r && r.ok) {
            push("muse-web", "Meta Muse", await r.json());
            return;
          }
        }
      }
    } catch (_) {}
  }

  for (const ms of [1500, 3500, 7000, 12000]) setTimeout(syncHost, ms);
  setInterval(() => { if (document.visibilityState === "visible" && !syncedOnce) syncHost(); }, 15000);
})();
"#;

    atomic_write(&dir.join("manifest.json"), manifest)?;
    atomic_write(&dir.join("background.js"), background_js)?;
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

pub fn start_loopback_bridge(
    local_wake: Arc<Notify>,
    statusbar_json: Arc<std::sync::RwLock<String>>,
) {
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
            let sb_state = statusbar_json.clone();
            tauri::async_runtime::spawn(async move {
                let Ok(Some((head, body_part))) =
                    tokio::time::timeout(Duration::from_secs(4), read_full_http_request(&mut stream))
                        .await
                else {
                    return;
                };
                let first_line = head.lines().next().unwrap_or("");

                if first_line.starts_with("OPTIONS ") {
                    let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    let _ = stream.write_all(resp.as_bytes()).await;
                    return;
                }

                if first_line.starts_with("GET /api/statusbar") || first_line.starts_with("GET /api/status") {
                    let payload = sb_state
                        .read()
                        .map(|g| g.clone())
                        .unwrap_or_else(|_| r#"{"text":"QuotaTray","level":"ok"}"#.into());
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        payload.len(),
                        payload
                    );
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

    #[test]
    fn login_browser_list_always_has_unique_ids_and_system_fallback() {
        let list = list_available_login_browsers();
        assert!(list.iter().any(|b| b.id == "system"));
        let mut seen = std::collections::HashSet::new();
        for b in &list {
            assert!(seen.insert(b.id.clone()), "duplicate browser id: {}", b.id);
        }
        assert!(open_url_in_browser("https://example.com", "invalid-browser-xyz").is_err());
    }
}
