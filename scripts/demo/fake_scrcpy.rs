//! A stand-in for `scrcpy.exe` used only for README screenshots: answers
//! `--version`, otherwise stays alive (so the app shows the phone as
//! "mirroring") until MirrorPilot stops it. Opens no window.
//! Build: `rustc -O fake_scrcpy.rs -o scrcpy.exe`.

fn main() {
    if std::env::args().any(|a| a == "--version" || a == "-v") {
        println!("scrcpy 3.3.1 (demo stand-in)");
        return;
    }
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}
