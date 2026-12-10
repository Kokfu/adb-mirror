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

| Metric | **ADB Mirror (Rust `v0.4`)** | Typical Electron `scrcpy` GUI | Typical Qt / Flutter GUI |
| :--- | :---: | :---: | :---: |
| **Total Disk Size** | **5.6 MB** (`4.45 MB` GUI + `1.17 MB` CLI) | ~180 – 300 MB | ~50 – 110 MB |
| **Runtime Dependencies** | **None** (uses your existing `adb` + `scrcpy`) | Bundled Chromium + Node.js | Qt / Flutter runtime DLLs |
| **GUI Private RAM (Idle)** | **~58 MB** (1 native process, ~0% CPU) | ~250 – 450 MB (4–6 processes) | ~80 – 150 MB |
| **3 Mirrored Phones + GUI** | **~255 MB total Private RAM** (~61 MB per `scrcpy`) | ~450 – 650+ MB | ~280 – 350 MB |
| **Headless Automation (No Windows)** | **~15 MB total RAM** (even for 10–30 devices) | N/A | N/A |
| **AI Agent / Script CLI** | **Built-in (`--json`, shared live state)** | Rarely built-in | Rarely built-in |

### Scaling Estimate for Multiple Devices

Formula: **Total Private RAM ≈ `70 MB` (GUI + `adb`) + `N × 61 MB` (at `1024px / 4M`)** *(or `N × 45 MB` at `800px / 30fps`)*.

| Mirrored Devices (`N`) | Est. Private RAM (`1024px`) | Est. Private RAM (`800px / 30fps`) | Wi-Fi Bandwidth (`4 Mbps` ea) | Recommended Setup |
| :---: | :---: | :---: | :---: | :--- |
| **1** | ~131 MB | ~115 MB | ~4 Mbps | USB or Wi-Fi (default) |
| **3** *(measured)* | **~255 MB** | ~205 MB | ~12 Mbps | 5 GHz Wi-Fi or USB |
| **5** | ~375 MB | ~295 MB | ~20 Mbps | 5 GHz Wi-Fi (`Wi-Fi optimize` ON) |
| **10** | ~680 MB | ~520 MB | ~40 Mbps | 5 GHz Wi-Fi (`800px / 30fps`) or powered USB hub |
| **20** | ~1.29 GB | ~970 MB | ~80 Mbps | Powered USB 3.0 hubs + `800px / 30fps` |
| **30** | ~1.90 GB | ~1.42 GB | ~120 Mbps | Powered USB hubs + 16 GB+ PC RAM (or headless `adb-mirror run` ≈ **15 MB**) |

*Measured on Windows 11 x64 (`v0.3.0`) mirroring 3 concurrent Wi-Fi Android phones (720×1612, 1080×2340, 1080×2400) via `scrcpy 4.1`.*

---

## Key Features

- **Built-In MCP Server (`adb-mirror mcp`) + Human Takeover** — Native pure-Rust **Model Context Protocol** stdio server exposing 20 typed tools (`list_devices`, `get_ui_tree`, `capture_screenshot`, `tap_text`, `unlock_devices`, `install_apk`, `read_logcat`, `run_automation`, etc.) for Claude Desktop, Cursor, Antigravity, and Codex — plus a 1-click **`Pause Agents`** toggle in the GUI (`PAUSED_BY_HUMAN`) so AI agents never fight your mouse.
- **No-Code Visual Automations & Macro Recorder (`Automations` tab)** — Build multi-device workflows without writing a single line of code! Pick which exact phones to run on (**`Run On:`** checkboxes saved per routine), start with **`+ Unlock`** (wakes, swipes up, and automatically enters each phone's DPAPI-encrypted saved Note/PIN if locked), add plain-English steps (*Open Website*, *Open App/Game* with 1-click **`Use Open App`** auto-detect & live phone app picker, *Tap by Text*, *If Text → Tap* conditional popup handler, *Wait for Text*, *Scroll/Page*, *Type*, *Button*, *Wait*, *Screenshot*), set an **`Every: 5m/15m/30m/60m`** interval schedule, **Export/Import JSON**, or click **`Record`** to capture live actions from any mirrored phone window.
- **Ultra-Fast Multi-Device Sync Control** — Toggle **`Sync Control: ON`** to replicate clicks, swipes, scrolls, Back/Home, and typing across all checked phones via a persistent **`monkey --port` TCP fast-path** (~15–25 ms per tap, with automatic fallback to serial `adb shell` pipes).
- **Live Device Telemetry, Batch APK Drag-and-Drop & DPAPI Security** — Live **Battery % & charging** badges on cards, **drag-and-drop `.apk` / files** onto the window to batch-install or push to all checked phones concurrently, **Windows DPAPI encryption** (`CryptProtectData`) for saved Notes/PINs, **single-instance window focus**, and 1-click **WinGet setup** if `scrcpy`/`adb` are missing.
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
1. Download **`adb-mirror-v0.6.0-windows-x64.zip`** from the [**Latest Release**](https://github.com/Kokfu/adb-mirror/releases/latest).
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
adb-mirror broadcast unlock --json                # Wake, swipe up & unlock phones using each device's saved Note/PIN
adb-mirror automations --json                     # List saved no-code automations
adb-mirror run "Browse Website & Scroll" --json   # Run a saved automation across all online devices
adb-mirror current-app --json                     # Detect currently open app/game package on phones
adb-mirror doctor --json                          # Check adb, scrcpy, devices & agent lock state
adb-mirror ui-tree <serial> --json                # Dump clickable/labeled UI elements & bounds
adb-mirror install-apk app.apk --json             # Batch-install APK onto all online devices
adb-mirror mcp                                    # Start built-in MCP stdio server for Claude/Cursor/Antigravity
adb-mirror stop --all --json                      # Stop all active mirror sessions
```

### Connect to Claude Desktop / Cursor / Antigravity via MCP
Add to your MCP config JSON:
```json
{
  "mcpServers": {
    "adb-mirror": {
      "command": "adb-mirror",
      "args": ["mcp"]
    }
  }
}
```

---

## Documentation & License

- **[GUIDE.md](./GUIDE.md)** — Complete user manual, Sync Control walkthrough, lockscreen/Xiaomi HyperOS tips, Wi-Fi tuning, `scrcpy` shortcuts, and AI agent integration.
- **[LICENSE](./LICENSE)** — MIT License.
