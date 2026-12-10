# ADB Mirror

[![CI & Release](https://github.com/Kokfu/adb-mirror/actions/workflows/ci.yml/badge.svg)](https://github.com/Kokfu/adb-mirror/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Kokfu/adb-mirror)](https://github.com/Kokfu/adb-mirror/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE)
[![Platform: Windows](https://img.shields.io/badge/Platform-Windows%20x64-0078D6.svg)](https://github.com/Kokfu/adb-mirror/releases)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)

**ADB Mirror** is an ultra-lightweight, native **Rust** desktop launcher, real-time **multi-device Sync Control** controller, and **AI-agent-friendly CLI** for [`scrcpy`](https://github.com/Genymobile/scrcpy) + `adb` on Windows.

Double-click one Desktop shortcut to mirror **1, 3, or 10+ Android phones concurrently** over USB or Wi-Fi — with **zero console popups**, **zero Electron/Chromium bloat**, and **full JSON CLI automation**.

> Looking for detailed instructions, shortcuts, lockscreen tips, or AI agent prompts? Read **[GUIDE.md](./GUIDE.md)**.

---

## Why ADB Mirror? (Measured Lightweight Benchmarks)

Unlike Electron wrappers that ship an entire Chromium browser + Node.js runtime, **ADB Mirror** compiles to two tiny native Windows binaries and lets `scrcpy` handle video directly over Direct3D11 hardware decoding.

| Metric | **ADB Mirror (Rust)** | Typical Electron `scrcpy` GUI | Typical Qt / Flutter GUI |
| :--- | :---: | :---: | :---: |
| **Total Disk Size** | **5.22 MB** (`4.21 MB` GUI + `1.01 MB` CLI) | ~180 – 300 MB | ~50 – 110 MB |
| **Runtime Dependencies** | **None** (uses your existing `adb` + `scrcpy`) | Bundled Chromium + Node.js | Qt / Flutter runtime DLLs |
| **GUI Private RAM (Idle)** | **~47 MB** (1 native process, ~0% CPU) | ~250 – 450 MB (4–6 processes) | ~80 – 150 MB |
| **3 Mirrored Phones + GUI** | **~231 MB total Private RAM** (~61 MB per `scrcpy`) | ~450 – 650+ MB | ~280 – 350 MB |
| **AI Agent / Script CLI** | **Built-in (`--json`, shared live state)** | Rarely built-in | Rarely built-in |

*Measured on Windows 11 x64 (`v0.3.0`) mirroring 3 concurrent Wi-Fi Android phones (720×1612, 1080×2340, 1080×2400) via `scrcpy 4.1`.*

---

## Key Features

- **No-Code Visual Automations & Macro Recorder (`Automations` tab)** — Build multi-device workflows without writing a single line of code! Pick a starter template, click **`+ Add Step`** (*Open Website*, *Open App/Game* with live phone app picker, *Tap by Text*, *Wait for Text*, *Scroll/Page*, *Type*, *Button*, *Wait*, *Screenshot*), or click **`Record`** to capture your live clicks/swipes/scrolls/typing from any mirrored phone window and replay them across all checked phones (`1x`–`20x` loops).
- **1-Click Multi-Device Concurrent Mirroring** — Dedicated non-overlapping `--port` ranges per device prevent tunnel collisions when launching multiple phones at once (`Mirror All` / `Stop All`), with automatic side-by-side window placement and a 1-click **`Tile`** button.
- **Real-Time Multi-Device Sync Control** — Toggle **`Sync Control: ON`** and click, long-press, drag/swipe, scroll, right-click (Back), middle-click (Home), or type inside **any** synced `scrcpy` window to replicate the exact same action simultaneously across all other checked phones. Uses normalized coordinates (`0.0..1.0 × wm size`), so it works even across mixed screen resolutions.
- **Custom Phone Names & Masked Private Notes** — Rename any phone (`Rename`) and store a local masked note/PIN beside each device (`Show` / `Hide` / `Copy` / `Edit`, stored strictly locally in `%LOCALAPPDATA%\adb-mirror\config.json`).
- **Smart Wi-Fi Management** — Built-in **Wi-Fi Auto-Optimize** (`1024px`, `4 Mbps`, `--no-audio`), 1-click **USB → Wi-Fi (`tcpip 5555`)**, **Android 11+ Wireless Pairing**, and **Saved Wi-Fi** 1-click reconnect pills.
- **Smart Auto-Reconnect & HID Keyboard** — Automatically recovers mirrors dropped by Xiaomi HyperOS (Android 14) lockscreen unlock resets or brief Wi-Fi drops (while respecting manual window closes). Includes **`HID keyboard` (`--keyboard=uhid`)** and **`Apply & Restart Mirrors`**.
- **Instant Screenshots & Folder Shortcut** — 1-click **`Shot`** per device + header **`Shots`** button to open `Pictures\ADB Mirror\` directly in Explorer.
- **AI Agent & Script Ready** — `adb-mirror.exe` shares live sessions with the GUI and outputs clean `--json` for every command (`list`, `status`, `start`, `stop`, `rename`, `note`, `tile`, `screenshot`, `wireless`, `pair`, `broadcast tap|swipe|key|text`).

---

## Smooth Download & Install (Windows)

### Prerequisites
Make sure `scrcpy` and `adb` are installed (1 command in PowerShell via WinGet):
```powershell
winget install Genymobile.scrcpy Google.PlatformTools
```

### Option 1: Pre-Built Release (Recommended — No Rust Required)
1. Download **`adb-mirror-v0.4.0-windows-x64.zip`** from the [**Latest Release**](https://github.com/Kokfu/adb-mirror/releases/latest).
2. Extract the zip folder.
3. Right-click **`install.ps1`** → **Run with PowerShell** (or run in PowerShell):
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\install.ps1
   ```
4. Done! Double-click **`ADB Mirror`** on your **Desktop** (or Start Menu), and use `adb-mirror` from any new terminal.

*(You can also double-click `adb-mirror-gui.exe` directly from the extracted folder for portable use without installing.)*

### Option 2: Build from Source (Rust)
```powershell
git clone https://github.com/Kokfu/adb-mirror.git
cd adb-mirror
cargo build --release
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

---

## Quick CLI & AI Agent Examples

Add `--json` to any command for structured output:

```powershell
adb-mirror status --json                          # Tool paths, devices, resolutions, active mirrors
adb-mirror start --all --json                     # Mirror all online devices concurrently (non-blocking)
adb-mirror tile --json                            # Arrange open mirrored windows side-by-side
adb-mirror rename <serial> "Test Phone 1" --json  # Set custom nickname
adb-mirror screenshot <serial> --out s.png --json # Capture PNG screenshot
adb-mirror broadcast tap 0.5 0.5 --json           # Tap center of all online devices simultaneously
adb-mirror broadcast key HOME --json              # Press Home on all online devices simultaneously
adb-mirror automations --json                     # List saved no-code automations
adb-mirror run "Browse Website & Scroll" --json   # Run a saved automation across all online devices
adb-mirror stop --all --json                      # Stop all active mirror sessions
```

---

## Documentation & License

- **[GUIDE.md](./GUIDE.md)** — Complete user manual, Sync Control walkthrough, lockscreen/Xiaomi HyperOS tips, Wi-Fi tuning, `scrcpy` shortcuts, and AI agent integration.
- **[LICENSE](./LICENSE)** — MIT License.
