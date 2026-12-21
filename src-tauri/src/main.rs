// Prevents additional console window on Windows in release GUI mode.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn attach_parent_console_if_cli() {
    if std::env::args_os().len() > 1 {
        unsafe extern "system" {
            fn GetStdHandle(n_std_handle: u32) -> *mut core::ffi::c_void;
            fn AttachConsole(dw_process_id: u32) -> i32;
        }
        const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5; // -11i32 as u32
        const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
        let invalid = (-1isize) as *mut core::ffi::c_void;
        // Safety: Only attach parent console when stdout is not already redirected to a pipe/file,
        // preserving piped CLI output (`quotatray status --json | ...`) while supporting interactive terminals.
        unsafe {
            let current_out = GetStdHandle(STD_OUTPUT_HANDLE);
            if current_out.is_null() || current_out == invalid {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
}

fn main() {
    #[cfg(windows)]
    attach_parent_console_if_cli();

    quotatray_lib::run()
}
