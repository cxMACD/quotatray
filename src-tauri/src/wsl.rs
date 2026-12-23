//! Zero-freeze WSL2 cross-subsystem AI credential & session log discovery (`12A`).
//!
//! Reads installed WSL2 distributions directly from `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss`
//! via Win32 Registry APIs (`< 0.3 ms`, zero `wsl.exe` child-process spawns) and probes
//! `\\wsl.localhost\<Distro>\home\<user>` with a strict bounded timeout (`650 ms`, memoized for 60s)
//! so Windows desktop users can seamlessly monitor Claude Code, Codex, Gemini CLI, and Kimi Code
//! running inside Ubuntu / Debian / Arch WSL2 environments.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[cfg(windows)]
use std::sync::{Mutex, OnceLock};
#[cfg(windows)]
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WslHome {
    pub distro: String,
    pub user: String,
    pub home_path: PathBuf,
    pub detected_tools: Vec<String>,
}

#[cfg(windows)]
type WslCacheSlot = Mutex<Option<(Instant, Vec<WslHome>)>>;

#[cfg(windows)]
static WSL_CACHE: OnceLock<WslCacheSlot> = OnceLock::new();

pub fn discover_wsl_homes() -> Vec<WslHome> {
    #[cfg(not(windows))]
    {
        Vec::new()
    }

    #[cfg(windows)]
    {
        let cache = WSL_CACHE.get_or_init(|| Mutex::new(None));
        if let Ok(guard) = cache.lock()
            && let Some((ts, ref list)) = *guard
            && ts.elapsed() < Duration::from_secs(60)
        {
            return list.clone();
        }

        let distros = read_lxss_distro_names();
        if distros.is_empty() {
            if let Ok(mut guard) = cache.lock() {
                *guard = Some((Instant::now(), Vec::new()));
            }
            return Vec::new();
        }

        // Probe `\\wsl.localhost\<Distro>\home` on a dedicated worker thread with a hard 650ms ceiling
        // so a sleeping 9P mount can never block QuotaTray's UI or polling loop.
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut out = Vec::new();
            for distro in distros {
                for prefix in [r"\\wsl.localhost", r"\\wsl$"] {
                    let root = PathBuf::from(format!(r"{prefix}\{distro}"));
                    let home_root = root.join("home");
                    let mut found_in_distro = false;
                    if let Ok(rd) = std::fs::read_dir(&home_root) {
                        for entry in rd.flatten().take(8) {
                            let user_dir = entry.path();
                            if !user_dir.is_dir() {
                                continue;
                            }
                            let user = entry.file_name().to_string_lossy().to_string();
                            let tools = detect_tools_in_home(&user_dir);
                            if !tools.is_empty() {
                                out.push(WslHome {
                                    distro: distro.clone(),
                                    user,
                                    home_path: user_dir,
                                    detected_tools: tools,
                                });
                                found_in_distro = true;
                            }
                        }
                    }
                    let root_user_dir = root.join("root");
                    if let Ok(meta) = std::fs::metadata(&root_user_dir)
                        && meta.is_dir()
                    {
                        let tools = detect_tools_in_home(&root_user_dir);
                        if !tools.is_empty() {
                            out.push(WslHome {
                                distro: distro.clone(),
                                user: "root".into(),
                                home_path: root_user_dir,
                                detected_tools: tools,
                            });
                            found_in_distro = true;
                        }
                    }
                    if found_in_distro {
                        break;
                    }
                }
            }
            let _ = tx.send(out);
        });

        let result = rx
            .recv_timeout(Duration::from_millis(650))
            .unwrap_or_default();
        if let Ok(mut guard) = cache.lock() {
            *guard = Some((Instant::now(), result.clone()));
        }
        result
    }
}

#[cfg(windows)]
fn detect_tools_in_home(home: &std::path::Path) -> Vec<String> {
    let mut tools = Vec::new();
    if home.join(".claude").exists() || home.join(".claude.json").exists() {
        tools.push("claude".into());
    }
    if home.join(".codex").exists() {
        tools.push("codex".into());
    }
    if home.join(".gemini").join("oauth_creds.json").exists() {
        tools.push("gemini".into());
    }
    if home.join(".kimi").exists() {
        tools.push("kimi-code".into());
    }
    tools
}

pub fn find_first_file_in_wsl(rel_path: &str) -> Option<(String, PathBuf)> {
    for h in discover_wsl_homes() {
        let cand = h.home_path.join(rel_path);
        if cand.is_file() {
            return Some((h.distro, cand));
        }
    }
    None
}

pub fn find_first_dir_in_wsl(rel_dir: &str) -> Option<(String, PathBuf)> {
    for h in discover_wsl_homes() {
        let cand = h.home_path.join(rel_dir);
        if cand.is_dir() {
            return Some((h.distro, cand));
        }
    }
    None
}

/// Reads installed WSL distribution names directly from `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss`
/// without spawning `wsl.exe` (skips `docker-desktop` utility distros).
#[cfg(windows)]
fn read_lxss_distro_names() -> Vec<String> {
    use core::ffi::c_void;
    use core::ptr::null_mut;

    const HKEY_CURRENT_USER: *mut c_void = -2147483647isize as *mut c_void; // 0x80000001
    const KEY_READ: u32 = 0x20019;
    const REG_SZ: u32 = 1;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(
            hkey: *mut c_void,
            subkey: *const u16,
            options: u32,
            sam: u32,
            result: *mut *mut c_void,
        ) -> i32;
        fn RegEnumKeyExW(
            hkey: *mut c_void,
            index: u32,
            name: *mut u16,
            name_len: *mut u32,
            reserved: *mut u32,
            class: *mut u16,
            class_len: *mut u32,
            last_write: *mut u64,
        ) -> i32;
        fn RegQueryValueExW(
            hkey: *mut c_void,
            value_name: *const u16,
            reserved: *mut u32,
            val_type: *mut u32,
            data: *mut u8,
            data_len: *mut u32,
        ) -> i32;
        fn RegCloseKey(hkey: *mut c_void) -> i32;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    let mut out = Vec::new();
    let lxss_path = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Lxss");
    let val_name = to_wide("DistributionName");

    unsafe {
        let mut h_lxss: *mut c_void = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, lxss_path.as_ptr(), 0, KEY_READ, &raw mut h_lxss) != 0
            || h_lxss.is_null()
        {
            return out;
        }

        let mut idx = 0u32;
        loop {
            let mut sub_buf = [0u16; 128];
            let mut sub_len = sub_buf.len() as u32;
            let rc = RegEnumKeyExW(
                h_lxss,
                idx,
                sub_buf.as_mut_ptr(),
                &raw mut sub_len,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            if rc != 0 {
                break;
            }
            idx += 1;

            let mut h_sub: *mut c_void = null_mut();
            if RegOpenKeyExW(h_lxss, sub_buf.as_ptr(), 0, KEY_READ, &raw mut h_sub) == 0
                && !h_sub.is_null()
            {
                let mut val_type = 0u32;
                let mut data_buf = [0u16; 128];
                let mut byte_len = (data_buf.len() * 2) as u32;
                if RegQueryValueExW(
                    h_sub,
                    val_name.as_ptr(),
                    null_mut(),
                    &raw mut val_type,
                    data_buf.as_mut_ptr().cast::<u8>(),
                    &raw mut byte_len,
                ) == 0
                    && val_type == REG_SZ
                    && byte_len >= 2
                {
                    let u16_len = (byte_len as usize / 2).saturating_sub(1);
                    let slice = &data_buf[..u16_len.min(data_buf.len())];
                    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                    if let Ok(name) = String::from_utf16(&slice[..end]) {
                        let lower = name.to_ascii_lowercase();
                        if !name.is_empty() && !lower.starts_with("docker-desktop") {
                            out.push(name);
                        }
                    }
                }
                let _ = RegCloseKey(h_sub);
            }
        }
        let _ = RegCloseKey(h_lxss);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wsl_discovery_never_panics_or_hangs() {
        let start = std::time::Instant::now();
        let _ = discover_wsl_homes();
        assert!(start.elapsed().as_millis() < 2000);
    }
}
