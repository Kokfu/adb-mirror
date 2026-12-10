//! Shared code for the deprecated `adb-mirror` / `adb-mirror-gui` launchers.
//!
//! They are a few hundred KB instead of a second copy of each program: they start the
//! MirrorPilot program that sits next to them, pass the command line through untouched
//! (raw, so quoting is never re-interpreted), share stdin/stdout/stderr with it and,
//! for the CLI, hand back its exit code.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;

/// Environment variable telling `mirrorpilot` it was started through the legacy alias,
/// with the alias's own file name as value (what clap would have shown as the program name).
pub const INVOKED_AS_VAR: &str = "MIRRORPILOT_INVOKED_AS";

/// The MirrorPilot program next to this launcher. Symlinks are resolved first: WinGet's
/// portable installs start programs through links in its `Links` folder.
pub fn sibling(target: &str) -> PathBuf {
    let file = format!("{target}{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .map(|p| std::fs::canonicalize(&p).map(strip_verbatim).unwrap_or(p))
        .and_then(|p| p.parent().map(|d| d.join(&file)))
        .unwrap_or_else(|| PathBuf::from(file))
}

/// `\\?\C:\x` -> `C:\x`, so the started program sees an ordinary path (it shows its own
/// path in AI app config snippets).
fn strip_verbatim(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => p,
    }
}

/// File name this launcher was invoked as (`adb-mirror.exe`, or `adb-mirror` from cmd).
pub fn invoked_as(default: &str) -> OsString {
    std::env::args_os()
        .next()
        .and_then(|a| PathBuf::from(a).file_name().map(|f| f.to_os_string()))
        .unwrap_or_else(|| default.into())
}

/// Everything after the program name on the raw Windows command line.
#[cfg(windows)]
pub fn raw_tail() -> OsString {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Environment::GetCommandLineW;
    let wide: Vec<u16> = unsafe {
        let p = GetCommandLineW();
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        std::slice::from_raw_parts(p, n).to_vec()
    };
    OsString::from_wide(tail_after_program(&wide))
}

/// Skips the program-name token the way the Windows C runtime does: a quoted name ends
/// at the next quote, an unquoted one at the first space or tab; following blanks go too.
pub fn tail_after_program(cmd: &[u16]) -> &[u16] {
    const QUOTE: u16 = b'"' as u16;
    let is_blank = |c: u16| c == b' ' as u16 || c == b'\t' as u16;
    let mut i = 0;
    if cmd.first() == Some(&QUOTE) {
        i = 1;
        while i < cmd.len() && cmd[i] != QUOTE {
            i += 1;
        }
        i = (i + 1).min(cmd.len());
    } else {
        while i < cmd.len() && !is_blank(cmd[i]) {
            i += 1;
        }
    }
    while i < cmd.len() && is_blank(cmd[i]) {
        i += 1;
    }
    &cmd[i..]
}

/// A command for `target` carrying this launcher's arguments exactly as typed.
pub fn forward(target: &str) -> Command {
    let mut cmd = Command::new(sibling(target));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let tail = raw_tail();
        if !tail.is_empty() {
            cmd.raw_arg(tail);
        }
    }
    #[cfg(not(windows))]
    {
        cmd.args(std::env::args_os().skip(1));
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::{strip_verbatim, tail_after_program};
    use std::path::PathBuf;

    #[test]
    fn plain_paths_for_the_started_program() {
        assert_eq!(
            strip_verbatim(PathBuf::from(r"\\?\C:\P\a.exe")),
            PathBuf::from(r"C:\P\a.exe")
        );
        assert_eq!(
            strip_verbatim(PathBuf::from(r"\\?\UNC\srv\s\a.exe")),
            PathBuf::from(r"\\?\UNC\srv\s\a.exe")
        );
        assert_eq!(
            strip_verbatim(PathBuf::from(r"C:\a.exe")),
            PathBuf::from(r"C:\a.exe")
        );
    }

    fn tail(s: &str) -> String {
        let w: Vec<u16> = s.encode_utf16().collect();
        String::from_utf16(tail_after_program(&w)).unwrap()
    }

    #[test]
    fn keeps_arguments_exactly_as_typed() {
        assert_eq!(tail("adb-mirror"), "");
        assert_eq!(tail("adb-mirror --json status"), "--json status");
        assert_eq!(
            tail("\"C:\\Program Files\\x\\adb-mirror.exe\"  type \"a \\\"b\\\"\""),
            "type \"a \\\"b\\\"\""
        );
        assert_eq!(tail("adb-mirror\tmcp"), "mcp");
        assert_eq!(tail("\"unterminated"), "");
    }
}
