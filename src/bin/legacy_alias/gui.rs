//! `adb-mirror-gui`: the pre-rename GUI launcher, kept for old shortcuts and scripts.
//! Opens `mirrorpilot-gui` (which focuses an already running window itself) and exits.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[path = "forward.rs"]
#[allow(dead_code)] // the CLI-only helpers
mod forward;

fn main() {
    #[cfg(windows)]
    unsafe {
        // Let the new window come to the front even though this launcher exits first.
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(
            windows_sys::Win32::UI::WindowsAndMessaging::ASFW_ANY,
        );
    }
    if forward::forward("mirrorpilot-gui").spawn().is_err() {
        std::process::exit(1);
    }
}
