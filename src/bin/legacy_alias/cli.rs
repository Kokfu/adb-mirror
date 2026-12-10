//! `adb-mirror`: the pre-rename command, kept working unchanged.
//!
//! Starts `mirrorpilot` with the same arguments, stdin, stdout and stderr and exits with
//! its exit code, so scripts, `--json` consumers and MCP client configs that call
//! `adb-mirror` see exactly what they saw before. Nothing extra is printed.

#[path = "forward.rs"]
mod forward;

use std::process::ExitCode;

fn main() -> ExitCode {
    // Ctrl+C / Ctrl+Break reach the child through the shared console; this launcher just
    // waits so it can hand back the child's real exit code.
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Console::SetConsoleCtrlHandler(None, 1);
    }
    let mut cmd = forward::forward("mirrorpilot");
    cmd.env(forward::INVOKED_AS_VAR, forward::invoked_as("adb-mirror"));
    match cmd.status() {
        Ok(status) => match status.code() {
            // Windows exit codes are 32-bit; `ExitCode` only carries a u8 portably.
            #[cfg(windows)]
            Some(code) => std::process::exit(code),
            #[cfg(not(windows))]
            Some(code) => ExitCode::from(code as u8),
            None => ExitCode::FAILURE,
        },
        Err(e) => {
            eprintln!(
                "adb-mirror: could not start {}: {e}",
                forward::sibling("mirrorpilot").display()
            );
            ExitCode::FAILURE
        }
    }
}
