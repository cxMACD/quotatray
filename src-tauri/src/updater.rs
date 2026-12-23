//! GitHub Releases SHA-256 verified updater & Full-Auto Silent In-Place Hot-Updater (`1A + 2A + 3A`).
//!
//! Capabilities:
//! 1. **`1A` Full-Auto Silent Hot-Update (Default `"silent"`, switchable to `"download"`, `"notify"`, `"off"`)**:
//!    Mandatorily verifies `SHA256SUMS.txt` using pure-Rust FIPS 180-4 SHA-256 before writing or executing.
//! 2. **`2A` Smart Dual-Mode In-Place Replacement**:
//!    - **Portable Single-File `.exe` Mode** (no sibling `uninstall.exe`): downloads `_x64_portable.zip`,
//!      verifies SHA-256, extracts `quotatray.exe`, atomically renames the live running `.exe` to
//!      `quotatray.exe.old`, writes the new `quotatray.exe` to the exact same path (preserving Windows
//!      Run registry & MCP host paths!), and restarts silently with `--minimized --upgraded-from <ver>`.
//!    - **Standard NSIS Installed Mode**: verifies `-setup.exe` SHA-256 and runs `/S` silent upgrade.
//! 3. **`3A` Boot Cleanup & Gentle Upgrade Toast**:
//!    Cleans up any leftover `quotatray.exe.old` on startup and checks 45s after boot + every 6 hours.

use crate::dpapi;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

const RELEASES_LATEST_API: &str = "https://api.github.com/repos/cxMACD/quotatray/releases/latest";
const RELEASES_PAGE_URL: &str = "https://github.com/cxMACD/quotatray/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub notes: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub portable_asset_name: Option<String>,
    pub portable_asset_url: Option<String>,
    pub sha256_url: Option<String>,
    pub is_portable: bool,
    pub security_vault: String,
}

/// Cleans up `quotatray.exe.old` left behind after an in-place portable hot-swap (`2A`).
pub fn cleanup_old_binary_on_boot() {
    if let Ok(exe) = std::env::current_exe() {
        let old = exe.with_extension("exe.old");
        if old.is_file() {
            let _ = std::fs::remove_file(&old);
        }
    }
}

/// Detects whether the current running Windows binary is a portable standalone `.exe`
/// (as opposed to an NSIS installation directory containing `uninstall.exe`).
pub fn is_portable_runtime() -> bool {
    #[cfg(windows)]
    {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let Some(dir) = exe.parent() else {
            return false;
        };
        !dir.join("uninstall.exe").is_file() && !dir.join("uninst.exe").is_file()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn parse_semver(tag: &str) -> Option<(u64, u64, u64)> {
    let clean = tag.trim().trim_start_matches(['v', 'V']);
    let core_part = clean.split(['-', '+']).next()?;
    let mut parts = core_part.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest_tag: &str) -> bool {
    match (parse_semver(current), parse_semver(latest_tag)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub fn parse_expected_sha256(sums_text: &str, asset_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim().trim_start_matches('\u{feff}');
        if trimmed.is_empty() {
            continue;
        }
        let mut cols = trimmed.split_whitespace();
        let hash = cols.next()?;
        let fname = cols.next()?.trim_start_matches('*');
        if fname.eq_ignore_ascii_case(asset_name)
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Pure-Rust FIPS 180-4 / RFC 6234 SHA-256 raw digest (zero external crate bloat, 100% safe).
pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (idx, word) in h.iter().enumerate() {
        out[idx * 4..idx * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex_encode(&sha256_bytes(data))
}

/// Pure-Rust RFC 2104 HMAC-SHA256 (used for Volcengine Ark OpenAPI SigV4 signing).
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256_bytes(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(msg);
    let inner_hash = sha256_bytes(&inner);

    let mut outer = [0u8; 96];
    outer[..64].copy_from_slice(&opad);
    outer[64..].copy_from_slice(&inner_hash);
    sha256_bytes(&outer)
}

type AssetPair = (String, String);

fn select_platform_assets(assets: &[Value]) -> (Option<AssetPair>, Option<AssetPair>, Option<String>) {
    let mut sha_url = None;
    let mut candidates: Vec<AssetPair> = Vec::new();

    for a in assets {
        let Some(name) = a["name"].as_str() else { continue };
        let Some(url) = a["browser_download_url"].as_str() else { continue };
        if name.eq_ignore_ascii_case("SHA256SUMS.txt") {
            sha_url = Some(url.to_string());
        } else {
            candidates.push((name.to_string(), url.to_string()));
        }
    }

    let installer = pick_best_installer(&candidates);
    let portable = candidates
        .iter()
        .find(|(n, _)| n.ends_with("_portable.zip"))
        .cloned();
    (installer, portable, sha_url)
}

fn pick_best_installer(candidates: &[AssetPair]) -> Option<AssetPair> {
    #[cfg(windows)]
    {
        if let Some(found) = candidates.iter().find(|(n, _)| n.ends_with("-setup.exe")) {
            return Some(found.clone());
        }
        if let Some(found) = candidates.iter().find(|(n, _)| n.ends_with(".msi")) {
            return Some(found.clone());
        }
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        if let Some(found) = candidates
            .iter()
            .find(|(n, _)| (n.contains("aarch64") || n.contains("arm64")) && n.ends_with(".dmg"))
        {
            return Some(found.clone());
        }
        if let Some(found) = candidates.iter().find(|(n, _)| n.ends_with(".dmg")) {
            return Some(found.clone());
        }
    }

    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        if let Some(found) = candidates
            .iter()
            .find(|(n, _)| (n.contains("x64") || n.contains("x86_64")) && n.ends_with(".dmg"))
        {
            return Some(found.clone());
        }
        if let Some(found) = candidates.iter().find(|(n, _)| n.ends_with(".dmg")) {
            return Some(found.clone());
        }
    }

    let _ = candidates;
    None
}

pub async fn check_for_update(http: &reqwest::Client) -> Result<UpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let resp = http
        .get(RELEASES_LATEST_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("连接 GitHub Releases 失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub Releases 返回 HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("解析版本信息失败: {e}"))?;

    let tag = body["tag_name"]
        .as_str()
        .unwrap_or(&current)
        .trim_start_matches(['v', 'V'])
        .to_string();
    let release_url = body["html_url"]
        .as_str()
        .unwrap_or(RELEASES_PAGE_URL)
        .to_string();
    let notes = body["body"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(600)
        .collect::<String>();
    let assets = body["assets"].as_array().cloned().unwrap_or_default();
    let (picked, portable, sha256_url) = select_platform_assets(&assets);

    Ok(UpdateInfo {
        has_update: is_newer_version(&current, &tag),
        current_version: current,
        latest_version: tag,
        release_url,
        notes,
        asset_name: picked.as_ref().map(|(n, _)| n.clone()),
        asset_url: picked.map(|(_, u)| u),
        portable_asset_name: portable.as_ref().map(|(n, _)| n.clone()),
        portable_asset_url: portable.map(|(_, u)| u),
        sha256_url,
        is_portable: is_portable_runtime(),
        security_vault: dpapi::vault_label().into(),
    })
}

async fn download_and_verify_asset(
    http: &reqwest::Client,
    asset_name: &str,
    asset_url: &str,
    sha256_url: Option<&str>,
    require_sha256: bool,
) -> Result<(String, PathBuf), String> {
    let safe_name: String = asset_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(*c, '.' | '-' | '_'))
        .collect();
    if safe_name.is_empty() {
        return Err("更新包文件名异常".into());
    }

    let dl_resp = http
        .get(asset_url)
        .timeout(Duration::from_secs(120))
        .send()
        .await
        .map_err(|e| format!("下载更新包失败: {e}"))?;
    if !dl_resp.status().is_success() {
        return Err(format!("下载更新包 HTTP {}", dl_resp.status()));
    }
    let bytes = dl_resp
        .bytes()
        .await
        .map_err(|e| format!("读取更新包字节流失败: {e}"))?;

    if let Some(sha_url) = sha256_url {
        let sums_resp = http
            .get(sha_url)
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| format!("下载 SHA256SUMS.txt 失败: {e}"))?;
        if !sums_resp.status().is_success() {
            return Err(format!("SHA256SUMS.txt HTTP {}", sums_resp.status()));
        }
        let sums_text = sums_resp.text().await.unwrap_or_default();
        if let Some(expected) = parse_expected_sha256(&sums_text, &safe_name) {
            let actual = sha256_hex(&bytes);
            if actual != expected {
                return Err(format!(
                    "更新包 SHA-256 校验不一致（期望 {}…，实际 {}…），已自动拦截升级",
                    &expected[..12],
                    &actual[..12]
                ));
            }
        } else if require_sha256 {
            return Err(format!("SHA256SUMS.txt 中未找到 {safe_name} 的签名记录，已终止静默升级"));
        }
    } else if require_sha256 {
        return Err("远端版本缺少 SHA256SUMS.txt 校验清单，已拒绝静默升级".into());
    }

    let dest = std::env::temp_dir().join(&safe_name);
    std::fs::write(&dest, &bytes)
        .map_err(|e| format!("写入更新包至临时目录失败: {e}"))?;
    Ok((safe_name, dest))
}

/// Applies an update either interactively or in 100% silent zero-popup mode (`1A + 2A`).
pub async fn download_and_apply_update_with_mode(
    app: &tauri::AppHandle,
    http: &reqwest::Client,
    silent: bool,
) -> Result<String, String> {
    let info = check_for_update(http).await?;
    if !info.has_update {
        return Err(format!("当前 v{} 已是最新版本", info.current_version));
    }

    // `2A` Smart Dual-Mode: Portable single-file `.exe` hot-swaps in place from `_x64_portable.zip`!
    #[cfg(windows)]
    if info.is_portable
        && let (Some(p_name), Some(p_url)) = (
            info.portable_asset_name.as_deref(),
            info.portable_asset_url.as_deref(),
        )
    {
        let (_safe, zip_path) = download_and_verify_asset(
            http,
            p_name,
            p_url,
            info.sha256_url.as_deref(),
            silent,
        )
        .await?;

        let cur_ver = info.current_version.clone();
        let applied_path = tauri::async_runtime::spawn_blocking(move || {
            apply_windows_portable_hotswap(&zip_path, &cur_ver)
        })
        .await
        .map_err(|e| format!("热更新工作线程异常: {e}"))??;

        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(350)).await;
            handle.exit(0);
        });
        return Ok(applied_path);
    }

    let asset_name = info
        .asset_name
        .as_deref()
        .ok_or_else(|| "未找到适配当前操作系统的安装包附件".to_string())?;
    let asset_url = info
        .asset_url
        .as_deref()
        .ok_or_else(|| "未找到安装包下载直链".to_string())?;

    let (_safe_name, dest) = download_and_verify_asset(
        http,
        asset_name,
        asset_url,
        info.sha256_url.as_deref(),
        silent,
    )
    .await?;

    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new(&dest);
        if silent && dest.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
            cmd.arg("/S");
        }
        cmd.spawn()
            .map_err(|e| format!("启动更新程序失败: {e}"))?;
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(650)).await;
            handle.exit(0);
        });
    }

    #[cfg(target_os = "macos")]
    {
        let _ = app;
        if !silent {
            std::process::Command::new("open")
                .arg(&dest)
                .spawn()
                .map_err(|e| format!("打开 DMG 镜像失败: {e}"))?;
        }
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (app, silent);
    }

    Ok(dest.display().to_string())
}

pub async fn download_and_apply_update(
    app: &tauri::AppHandle,
    http: &reqwest::Client,
) -> Result<String, String> {
    download_and_apply_update_with_mode(app, http, true).await
}

/// Extracts `quotatray.exe` from the verified `_x64_portable.zip`, atomically renames the live
/// running binary to `quotatray.exe.old`, writes the new binary to the exact same path, and
/// launches it silently (`--minimized --upgraded-from <old_ver>`).
#[cfg(windows)]
fn apply_windows_portable_hotswap(zip_path: &std::path::Path, prev_ver: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("获取当前可执行文件路径失败: {e}"))?;
    let stage_dir = std::env::temp_dir().join(format!("qt-hotswap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage_dir);
    std::fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("创建热更新解压目录失败: {e}"))?;

    // Windows 10/11 built-in `tar.exe -xf` extracts `.zip` in <80ms with zero external dependencies
    let tar_status = std::process::Command::new("tar.exe")
        .arg("-xf")
        .arg(zip_path)
        .arg("-C")
        .arg(&stage_dir)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status();

    let mut extracted_exe = stage_dir.join("quotatray.exe");
    if !tar_status.map(|s| s.success()).unwrap_or(false) || !extracted_exe.is_file() {
        let ps = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            zip_path.display(),
            stage_dir.display()
        );
        let _ = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
            .creation_flags(0x0800_0000)
            .status();
    }

    if !extracted_exe.is_file() {
        // Check one directory level down if zipped inside a folder
        if let Ok(rd) = std::fs::read_dir(&stage_dir) {
            for e in rd.flatten() {
                let cand = e.path().join("quotatray.exe");
                if cand.is_file() {
                    extracted_exe = cand;
                    break;
                }
            }
        }
    }

    let new_bytes = std::fs::read(&extracted_exe)
        .map_err(|e| format!("未在便携包内找到有效的 quotatray.exe: {e}"))?;
    if new_bytes.len() < 512_000 || !new_bytes.starts_with(b"MZ") {
        let _ = std::fs::remove_dir_all(&stage_dir);
        return Err("解压出的可执行文件头校验异常，已中止替换".into());
    }

    let old_exe = current_exe.with_extension("exe.old");
    let _ = std::fs::remove_file(&old_exe);
    std::fs::rename(&current_exe, &old_exe)
        .map_err(|e| format!("原地重命名旧版进程文件失败: {e}"))?;

    if let Err(write_err) = std::fs::write(&current_exe, &new_bytes) {
        // Roll back immediately so the user's binary is never left missing!
        let _ = std::fs::rename(&old_exe, &current_exe);
        let _ = std::fs::remove_dir_all(&stage_dir);
        return Err(format!("写入新版可执行文件失败（已自动回滚）: {write_err}"));
    }

    let _ = std::fs::remove_dir_all(&stage_dir);
    let _ = std::fs::remove_file(zip_path);

    std::process::Command::new(&current_exe)
        .args(["--minimized", "--upgraded-from", prev_ver])
        .spawn()
        .map_err(|e| format!("启动新版本进程失败: {e}"))?;

    Ok(current_exe.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn sha256_matches_official_nist_fips_180_4_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn parses_sha256sums_manifest() {
        let manifest = "12d080b9d4beb6ed53f31ac6af8a43dfdec990a16be6f3591f193ae30987af0e  QuotaTray_1.0.0_x64-setup.exe\n";
        assert_eq!(
            parse_expected_sha256(manifest, "QuotaTray_1.0.0_x64-setup.exe").as_deref(),
            Some("12d080b9d4beb6ed53f31ac6af8a43dfdec990a16be6f3591f193ae30987af0e")
        );
    }

    proptest! {
        #[test]
        fn semver_comparison_is_irreflexive_and_monotonic(
            maj in 0u64..20,
            min in 0u64..50,
            pat in 0u64..100,
            bump in 1u64..10,
        ) {
            let v1 = format!("v{maj}.{min}.{pat}");
            let v2 = format!("{maj}.{min}.{}", pat + bump);
            prop_assert!(!is_newer_version(&v1, &v1));
            prop_assert!(is_newer_version(&v1, &v2));
            prop_assert!(!is_newer_version(&v2, &v1));
        }
    }
}
