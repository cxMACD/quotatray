//! Runtime local desktop application icon extractor (Windows Start Menu `.lnk` / `.ico` -> PNG Data URI).
//!
//! Zero copyrighted icon bitmaps are bundled in the repository (100% clean MIT). At runtime on Windows,
//! QuotaTray reads the user's own installed app shortcuts (`Antigravity`, `Claude`, `Trae`, `Qoder`,
//! `WorkBuddy`, `ZCode`, `Cursor`, `Kimi`) via Win32 `SHGetFileInfoW` + 32-bit ARGB DIB rendering so the
//! tray panel and dock bar display the exact native icons installed on the user's machine.

use std::collections::HashMap;
use std::sync::OnceLock;

static ICON_CACHE: OnceLock<HashMap<String, String>> = OnceLock::new();

pub fn get_cached_icons() -> HashMap<String, String> {
    ICON_CACHE.get_or_init(load_platform_icons).clone()
}

/// Minimal safe RFC 2083 PNG encoder (32-bit RGBA, uncompressed zlib blocks + Adler32 + CRC32).
#[cfg(any(windows, test))]
pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    fn crc32(data: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if (crc & 1) != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    fn adler32(data: &[u8]) -> u32 {
        let mut a: u32 = 1;
        let mut b: u32 = 0;
        for &byte in data {
            a = (a + u32::from(byte)) % 65_521;
            b = (b + a) % 65_521;
        }
        (b << 16) | a
    }

    fn write_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(tag);
        out.extend_from_slice(payload);
        let crc = crc32(&out[start..]);
        out.extend_from_slice(&crc.to_be_bytes());
    }

    let row_bytes = (width as usize) * 4;
    let mut raw = Vec::with_capacity((row_bytes + 1) * (height as usize));
    for y in 0..(height as usize) {
        raw.push(0); // Filter type 0 (None)
        let start = y * row_bytes;
        raw.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    // Zlib stream wrapping stored DEFLATE blocks (max 65535 bytes/block)
    let mut zlib = Vec::with_capacity(raw.len() + 32);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let chunks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (idx, block) in chunks.iter().enumerate() {
        let is_last = idx + 1 == chunks.len();
        zlib.push(u8::from(is_last));
        let len = block.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit Truecolor with Alpha (RGBA)
    write_chunk(&mut png, b"IHDR", &ihdr);
    write_chunk(&mut png, b"IDAT", &zlib);
    write_chunk(&mut png, b"IEND", &[]);
    png
}

#[cfg(windows)]
fn load_platform_icons() -> HashMap<String, String> {
    use base64::Engine;
    use std::path::{Path, PathBuf};

    let mut map = HashMap::new();

    // 1. Check Qoder's dedicated high-res application-icons `.ico` (embeds crystal-clear PNG frames)
    if let Some(roaming) = dirs::config_dir() {
        for folder in ["com.qodercn.app.stable", "com.qoder.app.stable"] {
            let ico_dir = roaming.join(folder).join("application-icons");
            if let Ok(entries) = std::fs::read_dir(&ico_dir) {
                for e in entries.flatten() {
                    let p = e.path();
                    if p.extension().is_some_and(|x| x == "ico")
                        && let Some(uri) = extract_embedded_png_from_ico(&p)
                    {
                        map.insert("qoder".to_string(), uri);
                        break;
                    }
                }
            }
            if map.contains_key("qoder") {
                break;
            }
        }
    }

    // 2. Scan Start Menu `.lnk` shortcuts across User & ProgramData Start Menus
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(roaming) = dirs::config_dir() {
        roots.push(
            roaming
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        roots.push(
            PathBuf::from(pd)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }

    let mut lnks = Vec::new();
    for r in &roots {
        collect_lnks(r, 0, &mut lnks);
    }

    for lnk in lnks {
        let stem = lnk
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let Some(brand) = match_shortcut_brand(&stem) else {
            continue;
        };
        if map.contains_key(brand) {
            continue;
        }
        if let Some(rgba) = render_shell_icon_rgba(&lnk, 48) {
            let png = encode_rgba_png(48, 48, &rgba);
            let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
            map.insert(brand.to_string(), format!("data:image/png;base64,{b64}"));
        }
    }

    fn collect_lnks(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        if depth > 3 || out.len() > 200 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_lnks(&p, depth + 1, out);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                out.push(p);
            }
        }
    }

    fn match_shortcut_brand(stem: &str) -> Option<&'static str> {
        if (stem == "antigravity" || stem == "antigravity ide") && !stem.contains("manager") {
            return Some("antigravity");
        }
        if stem == "claude" {
            return Some("claude");
        }
        if stem.starts_with("trae") && !stem.contains("uninstall") {
            return Some("trae");
        }
        if stem.starts_with("qoder") && !stem.contains("uninstall") && !stem.contains("work") {
            return Some("qoder");
        }
        if (stem.contains("workbuddy") || stem.contains("codebuddy")) && !stem.contains("uninstall") {
            return Some("codebuddy");
        }
        if stem.starts_with("zcode") && !stem.contains("uninstall") {
            return Some("zcode");
        }
        if stem == "cursor" {
            return Some("cursor");
        }
        if stem.starts_with("windsurf") && !stem.contains("uninstall") {
            return Some("windsurf");
        }
        None
    }

    fn extract_embedded_png_from_ico(path: &Path) -> Option<String> {
        let data = std::fs::read(path).ok()?;
        let sig = b"\x89PNG\r\n\x1a\n";
        let iend = b"IEND\xae\x42\x60\x82";
        // Pick the last (highest-resolution) embedded PNG frame in the `.ico` container
        let start = data.windows(sig.len()).rposition(|w| w == sig)?;
        let rel_end = data[start..].windows(iend.len()).position(|w| w == iend)?;
        let png_slice = &data[start..start + rel_end + iend.len()];
        let b64 = base64::engine::general_purpose::STANDARD.encode(png_slice);
        Some(format!("data:image/png;base64,{b64}"))
    }

    map
}

#[cfg(windows)]
fn render_shell_icon_rgba(path: &std::path::Path, size: i32) -> Option<Vec<u8>> {
    use core::ffi::c_void;
    use core::ptr::{null, null_mut};
    use std::os::windows::ffi::OsStrExt;

    const SHGFI_ICON: u32 = 0x0000_0100;
    const SHGFI_LARGEICON: u32 = 0x0000_0000;
    const DI_NORMAL: u32 = 0x0003;
    const DIB_RGB_COLORS: u32 = 0;
    const BI_RGB: u32 = 0;

    #[repr(C)]
    struct ShFileInfoW {
        h_icon: *mut c_void,
        i_icon: i32,
        dw_attributes: u32,
        sz_display_name: [u16; 260],
        sz_type_name: [u16; 80],
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetFileInfoW(
            psz_path: *const u16,
            dw_file_attributes: u32,
            psfi: *mut ShFileInfoW,
            cb_file_info: u32,
            u_flags: u32,
        ) -> usize;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn DrawIconEx(
            hdc: *mut c_void,
            x_left: i32,
            y_top: i32,
            h_icon: *mut c_void,
            cx_width: i32,
            cy_width: i32,
            istep_if_ani_cur: u32,
            hbr_flicker_free_draw: *mut c_void,
            di_flags: u32,
        ) -> i32;
        fn DestroyIcon(h_icon: *mut c_void) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        fn DeleteDC(hdc: *mut c_void) -> i32;
        fn CreateDIBSection(
            hdc: *mut c_void,
            pbmi: *const BitmapInfoHeader,
            usage: u32,
            ppv_bits: *mut *mut u8,
            h_section: *mut c_void,
            offset: u32,
        ) -> *mut c_void;
        fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
        fn DeleteObject(ho: *mut c_void) -> i32;
    }

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut shfi = ShFileInfoW {
        h_icon: null_mut(),
        i_icon: 0,
        dw_attributes: 0,
        sz_display_name: [0; 260],
        sz_type_name: [0; 80],
    };

    // Safety: standard Win32 GDI/Shell32 calls with deterministic handle cleanup before return.
    unsafe {
        let res = SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut shfi,
            core::mem::size_of::<ShFileInfoW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res == 0 || shfi.h_icon.is_null() {
            return None;
        }

        let hdc = CreateCompatibleDC(null_mut());
        if hdc.is_null() {
            let _ = DestroyIcon(shfi.h_icon);
            return None;
        }

        let bmi = BitmapInfoHeader {
            bi_size: core::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: size,
            bi_height: -size, // Top-down DIB
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: (size * size * 4) as u32,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };

        let mut bits: *mut u8 = null_mut();
        let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if hbmp.is_null() || bits.is_null() {
            let _ = DeleteDC(hdc);
            let _ = DestroyIcon(shfi.h_icon);
            return None;
        }

        let old = SelectObject(hdc, hbmp);
        let pixel_count = (size * size) as usize;
        core::slice::from_raw_parts_mut(bits, pixel_count * 4).fill(0);

        let drawn = DrawIconEx(
            hdc,
            0,
            0,
            shfi.h_icon,
            size,
            size,
            0,
            null_mut(),
            DI_NORMAL,
        );

        let mut out = vec![0u8; pixel_count * 4];
        if drawn != 0 {
            let raw = core::slice::from_raw_parts(bits, pixel_count * 4);
            let mut any_visible = false;
            for i in 0..pixel_count {
                let b = raw[i * 4];
                let g = raw[i * 4 + 1];
                let r = raw[i * 4 + 2];
                let a = raw[i * 4 + 3];
                if a > 0 {
                    any_visible = true;
                }
                // Strip Win32 GDI premultiplied white-matte fringe on translucent icon edges
                if a > 0 && a < 185 && r > 236 && g > 236 && b > 236 {
                    out[i * 4] = 0;
                    out[i * 4 + 1] = 0;
                    out[i * 4 + 2] = 0;
                    out[i * 4 + 3] = 0;
                } else {
                    out[i * 4] = r;
                    out[i * 4 + 1] = g;
                    out[i * 4 + 2] = b;
                    out[i * 4 + 3] = a;
                }
            }
            // Fallback for legacy 24-bit icons whose alpha channel was left 0 by GDI
            if !any_visible {
                for i in 0..pixel_count {
                    let has_rgb = out[i * 4] != 0 || out[i * 4 + 1] != 0 || out[i * 4 + 2] != 0;
                    out[i * 4 + 3] = if has_rgb { 255 } else { 0 };
                }
            }
        }

        let _ = SelectObject(hdc, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(hdc);
        let _ = DestroyIcon(shfi.h_icon);
        let _ = null::<c_void>();

        (drawn != 0 && out.iter().skip(3).step_by(4).any(|&a| a > 0)).then_some(out)
    }
}

#[cfg(not(windows))]
fn load_platform_icons() -> HashMap<String, String> {
    HashMap::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_rgba_png_header_and_iend() {
        let px = vec![255u8, 0, 128, 255, 0, 200, 100, 128, 10, 20, 30, 255, 0, 0, 0, 0];
        let png = encode_rgba_png(2, 2, &px);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.ends_with(b"IEND\xae\x42\x60\x82"));
    }
}
