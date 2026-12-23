//! Native desktop window polish & HUD ergonomics (Windows 11 DWM border elimination,
//! click-through transparent HUD mode, and fullscreen game/presentation auto-hide).
//!
//! Root-cause fix for white borders on rounded/circular transparent windows:
//! On Windows 11, borderless `WebviewWindow` HWNDs still receive a 1px DWM frame border
//! (`DWMWA_BORDER_COLOR`) and system corner rounding halo unless explicitly suppressed via
//! `DwmSetWindowAttribute(DWMWA_BORDER_COLOR = DWMWA_COLOR_NONE)` + `DWMWCP_DONOTROUND` +
//! `shadow(false)` + transparent WebView2 background color `(0, 0, 0, 0)`.

use tauri::WebviewWindow;

/// Eliminates the Windows 11 1px white/grey DWM outer frame border and corner shadow halo.
pub fn apply_frameless_transparent_style(win: &WebviewWindow) {
    let _ = win.set_shadow(false);

    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        use core::ffi::c_void;

        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        const DWMWA_BORDER_COLOR: u32 = 34;
        const DWMWCP_DONOTROUND: u32 = 1;
        const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;

        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(
                hwnd: *mut c_void,
                dw_attribute: u32,
                pv_attribute: *const c_void,
                cb_attribute: u32,
            ) -> i32;
        }

        // Safety: passing valid HWND and stack-allocated u32 attribute values matching Win11 DWM ABI.
        unsafe {
            let raw_hwnd = hwnd.0;
            let no_border: u32 = DWMWA_COLOR_NONE;
            let _ = DwmSetWindowAttribute(
                raw_hwnd,
                DWMWA_BORDER_COLOR,
                (&raw const no_border).cast::<c_void>(),
                core::mem::size_of::<u32>() as u32,
            );
            let no_round: u32 = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(
                raw_hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const no_round).cast::<c_void>(),
                core::mem::size_of::<u32>() as u32,
            );
        }
    }
}

/// Enables or disables OS-level mouse click-through (`WS_EX_TRANSPARENT | WS_EX_LAYERED`) on the
/// desktop dock capsule so clicks pass directly to the editor or browser underneath.
pub fn set_window_click_through(win: &WebviewWindow, click_through: bool) {
    let _ = win.set_ignore_cursor_events(click_through);

    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        use core::ffi::c_void;

        const GWL_EXSTYLE: i32 = -20;
        const WS_EX_TRANSPARENT: isize = 0x0000_0020;
        const WS_EX_LAYERED: isize = 0x0008_0000;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetWindowLongPtrW(hwnd: *mut c_void, n_index: i32) -> isize;
            fn SetWindowLongPtrW(hwnd: *mut c_void, n_index: i32, dw_new_long: isize) -> isize;
        }

        unsafe {
            let raw_hwnd = hwnd.0;
            let cur = GetWindowLongPtrW(raw_hwnd, GWL_EXSTYLE);
            let next = if click_through {
                cur | WS_EX_LAYERED | WS_EX_TRANSPARENT
            } else {
                cur & !WS_EX_TRANSPARENT
            };
            if next != cur {
                let _ = SetWindowLongPtrW(raw_hwnd, GWL_EXSTYLE, next);
            }
        }
    }
}

/// Detects whether the user is currently running a fullscreen game, fullscreen video, or presentation
/// so QuotaTray can automatically hide the floating capsule and suppress non-critical popups (`9A`).
pub fn is_fullscreen_busy() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn SHQueryUserNotificationState(pquns: *mut i32) -> i32;
        }

        // QUNS_BUSY = 2 (fullscreen app / F11 video), QUNS_RUNNING_D3D_FULL_SCREEN = 3, QUNS_PRESENTATION_MODE = 4
        let mut state: i32 = 0;
        let hr = unsafe { SHQueryUserNotificationState(&raw mut state) };
        if hr == 0 {
            return matches!(state, 2..=4);
        }
        false
    }

    #[cfg(not(windows))]
    {
        false
    }
}
