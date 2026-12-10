# ADB Mirror

Lightweight, native Rust GUI, real-time multi-device **Sync Control**, and agent-friendly CLI for concurrent Android screen mirroring powered by `scrcpy` and `adb`.

> See **[GUIDE.md](./GUIDE.md)** for the full step-by-step user guide, Sync Control walkthrough, lockscreen tips, Wi-Fi optimization, `scrcpy` shortcuts, and AI agent instructions.

## Highlights

- **Zero-console native Windows GUI** (`adb-mirror-gui.exe`, ~4 MB): instant startup, auto-refreshing device list (USB, Wi-Fi, Emulator), custom phone **Rename**, 1-click **Mirror / Stop**, **Mirror All / Stop All**, **Shots Folder** shortcut, 1-click **USB → Wi-Fi**, **Android 11+ Pair**, saved Wi-Fi hosts, and **Wi-Fi Auto-Optimize**.
- **Real-time Multi-Device Sync Control**: toggle **Sync Control ON** to broadcast clicks, long-presses, drags/swipes, scrolls, right-click (Back), middle-click (Home), and keyboard typing from any mirrored `scrcpy` window to all other synced devices concurrently (normalized coordinates work across same-size or mixed resolutions).
- **Agent-friendly CLI** (`adb-mirror.exe`, ~0.9 MB): shares live session state with the GUI, supports `--json` on every command, never blocks on `start`, and includes `broadcast tap|swipe|key|text`, `rename`, `screenshot`, `pair`, and `open-shots`.

## Quick Build & Install (Windows)

```powershell
cargo build --release
powershell -ExecutionPolicy Bypass -File .\install.ps1
```
