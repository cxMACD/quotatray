// Prevents additional console window on Windows in release GUI mode.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn attach_parent_console_if_cli() {
    let mut args = std::env::args_os().skip(1);
    let Some(first) = args.next() else {
        return;
    };
    // `mcp` and `statusline` always communicate over clean stdio JSON pipes — never touch AttachConsole.
    if first == "mcp" || first == "statusline" {
        return;
    }
    unsafe extern "system" {
        fn GetStdHandle(n_std_handle: u32) -> *mut core::ffi::c_void;
        fn AttachConsole(dw_process_id: u32) -> i32;
    }
    const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5; // -11i32 as u32
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    let invalid = (-1isize) as *mut core::ffi::c_void;
    unsafe {
        let current_out = GetStdHandle(STD_OUTPUT_HANDLE);
        if current_out.is_null() || current_out == invalid {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

fn main() {
    #[cfg(windows)]
    attach_parent_console_if_cli();

    quotatray_lib::run()
}
