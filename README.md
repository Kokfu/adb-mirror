# ADB Mirror

[![CI & Release](https://github.com/Kokfu/adb-mirror/actions/workflows/ci.yml/badge.svg)](https://github.com/Kokfu/adb-mirror/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Kokfu/adb-mirror)](https://github.com/Kokfu/adb-mirror/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE)
[![Platform: Windows x64](https://img.shields.io/badge/Platform-Windows%20x64-0078D6.svg)](https://github.com/Kokfu/adb-mirror/releases/latest)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)
[![MCP Server: 20 Tools](https://img.shields.io/badge/MCP%20Server-20%20Tools-7C3AED.svg)](#5-built-in-mcp-server-claude-desktop-cursor-antigravity--codex)

**Ultra-lightweight native Rust multi-device Android mirroring GUI, sub-40 ms Sync Control, no-code visual Automations, and a built-in 20-tool MCP server — powered by `scrcpy` + `adb`.**

Mirror, control, record, and automate **1, 3, or 10+ physical Android phones concurrently** over USB or Wi-Fi from a **5.96 MB** native Windows footprint — with **zero Electron/Chromium bloat**, **zero console popups**, **DPAPI-encrypted device PINs**, and **Human-in-the-Loop AI safety**.

> Need lockscreen/HyperOS tips, Wi-Fi tuning, or full keyboard shortcuts? Read **[GUIDE.md](./GUIDE.md)** · See what's new in **[CHANGELOG.md](./CHANGELOG.md)**.

---

## Architecture

```mermaid
flowchart LR
    Human["Human Operator"] --> GUI["adb-mirror-gui.exe<br/>(Native Rust / egui · 4.55 MB)"]
    Agents["AI Agents & Scripts<br/>(Claude · Cursor · Antigravity · Codex · PowerShell)"] --> CLI["adb-mirror.exe<br/>(CLI --json & MCP stdio · 1.41 MB)"]

    GUI <--> State["Shared Local State<br/>%LOCALAPPDATA%\adb-mirror\<br/>config.json (DPAPI) · sessions.json · automations.json"]
    CLI <--> State

    GUI --> Sync["Sync Control Engine<br/>Win32 Hooks + monkey --port TCP<br/>(fallback: serial adb shell)"]
    GUI --> Scrcpy["Detached scrcpy Windows<br/>Unique --port ranges · D3D11 · --record"]
    CLI --> Scrcpy
    CLI --> ADB["Parallel ADB Worker Pool<br/>uiautomator · screencap · apk · logcat"]

    Sync --> Phones["Physical Android Fleet<br/>(USB & Wi-Fi · Mixed Resolutions & OEMs)"]
    Scrcpy --> Phones
    ADB --> Phones
```

---

## Market Comparison

How **ADB Mirror** compares objectively against leading ADB/`scrcpy` mirroring tools:

| Tool | Tech Stack | Footprint (Disk / Idle RAM) | Multi-Device Sync Control | No-Code Visual Automations & Recorder | Built-in MCP Server + Human Guard | Structured `--json` CLI | Price / License |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **ADB Mirror** | **Rust (native)** | **~6.0 MB / ~48 MB** | **Yes** (`monkey` TCP ~26–39 ms) | **Yes** (Builder, Macro Recorder, Scheduler) | **Yes** (20 tools + Vision + `PAUSED_BY_HUMAN`) | **Yes** (pipe-safe) | **Free (MIT)** |
| **Vanilla `scrcpy`** | C / SDL2 | ~8 MB / ~60 MB per phone | No | No | No | No (CLI flags only) | Free (Apache-2.0) |
| **QtScrcpy** | C++ / Qt | ~50–80 MB / ~90–150 MB | Yes (Group Control) | Key-map scripts (gaming) | No | No | Free (Apache-2.0) |
| **Escrcpy** | Electron / Node | ~180–300 MB / ~250–450 MB | Yes (Group Control) | Yes (Workflow / Copilot) | Copilot / MCP | No | Free (Apache-2.0) |
| **Scrcpy-GUI / `scrcpy_buddy`** | Electron / Flutter | ~50–200 MB / ~100–300 MB | No | Profiles only | No | No | Free (MIT / GPL) |
| **Porthole / OmaDroid** | Native / Tray | Lightweight | No | No | No | No | Free (OSS) |
| **`ws-scrcpy`** | Node.js / Web | Node + Browser | Multi-tab view | No | No | No | Free (MIT) |
| **Vysor** | Proprietary / Electron | ~150–250 MB / ~200–400 MB | Pro / Share | No | Pro / MCP | Limited | Freemium (Paid Pro) |

**Where ADB Mirror stands out:**
- **10–40× smaller than Electron wrappers** (~6 MB total binaries, ~48 MB idle Private RAM, zero bundled Chromium/Node/Qt DLLs).
- **Real-world OEM reliability** — non-overlapping `--port` allocation, HyperOS/Wi-Fi Auto-Reconnect, Xiaomi Dual-Apps `--user 0` URL launching, Windows DPAPI PIN encryption, and graceful `WM_CLOSE` shutdown that cleanly finalizes `--record` MP4 files.
- **First-class AI Agent & Human coexistence** — pure-Rust MCP stdio server with optional base64 `inline_image` screenshots + a 1-click **`Pause Agents`** (`PAUSED_BY_HUMAN`) safety lock.

---

## Verified Benchmarks (`v0.7.0`)

All metrics below were measured directly on **Windows 11 x64** with **3 concurrent Wi-Fi Android phones** (OPPO A76 `720×1612` Android 13, Huawei Nova 2i `1080×2340` Android 10, Xiaomi 11T `1080×2400` Android 14) running `scrcpy 4.1` and `adb 1.0.41`:

### 1. Footprint & Speed

| Metric | **ADB Mirror `v0.7.0` (Measured)** | Typical Electron GUI |
| :--- | :---: | :---: |
| **Binary Size (Unpacked)** | **5.96 MB** (`4.55 MB` GUI + `1.41 MB` CLI) | ~180 – 300 MB |
| **Release `.zip` Download** | **~2.85 MB** | ~80 – 140 MB |
| **GUI Private RAM (Idle)** | **48.1 MB** (1 native process, ~0% CPU) | ~250 – 450 MB (4–6 processes) |
| **3 Mirrored Wi-Fi Phones + GUI + ADB** | **257.0 MB total Private RAM** (`50.2` GUI + `186.7` 3×`scrcpy` + `20.1` `adb`) | ~450 – 650+ MB |
| **Headless Automation (`adb-mirror run`)** | **~15 MB total RAM** (no GUI or video windows) | N/A |
| **CLI Cold-Start (`adb-mirror --version`)** | **14 – 41 ms** | ~400 – 1,500 ms |

### 2. Sync Control Input Latency (`monkey --port` TCP vs `adb shell input`)

| Device (over Wi-Fi ADB) | **`monkey --port` TCP Fast-Path** | Standard `adb shell input` | Speedup |
| :--- | :---: | :---: | :---: |
| **Xiaomi 11T** (Android 14, HyperOS) | **25.8 ms avg** *(20.4 ms min)* | 120.0 ms avg | **4.7× faster** |
| **Huawei Nova 2i** (Android 10, EMUI) | **34.9 ms avg** *(19.8 ms min)* | 1,228.8 ms avg | **35.2× faster** |
| **OPPO A76** (Android 13, ColorOS) | **39.4 ms avg** *(18.3 ms min)* | 134.2 ms avg | **3.4× faster** |

### 3. Multi-Device Scaling Estimate (1 to 30 Devices)

Formula: **Total Private RAM ≈ `70 MB` (GUI + `adb`) + `N × 62 MB` (`1024px / 4M`)** *(or `N × 45 MB` at `800px / 30fps`)*.

| Devices (`N`) | Est. Private RAM (`1024px`) | Est. Private RAM (`800px / 30fps`) | Wi-Fi Bandwidth (`4 Mbps` ea) | Recommended Setup |
| :---: | :---: | :---: | :---: | :--- |
| **1** | ~132 MB | ~115 MB | ~4 Mbps | USB or Wi-Fi (default) |
| **3** *(measured)* | **257 MB** | ~205 MB | ~12 Mbps | 5 GHz Wi-Fi or USB |
| **5** | ~380 MB | ~295 MB | ~20 Mbps | 5 GHz Wi-Fi (`Wi-Fi optimize` ON) |
| **10** | ~690 MB | ~520 MB | ~40 Mbps | 5 GHz Wi-Fi (`800px / 30fps`) or powered USB hub |
| **20** | ~1.31 GB | ~970 MB | ~80 Mbps | Powered USB 3.0 hubs + `800px / 30fps` |
| **30** | ~1.93 GB | ~1.42 GB | ~120 Mbps | Powered USB hubs + 16 GB+ RAM *(or headless `adb-mirror run` ≈ **15 MB**)* |

---

## 3-Step Download & Install (Windows)

### Step 1: Install Prerequisites (`scrcpy` & `adb`)
Run once in PowerShell *(or let ADB Mirror's 1-click **"Install via WinGet"** banner do it for you)*:
```powershell
winget install Genymobile.scrcpy Google.PlatformTools
```

### Step 2: Download the Release Zip
Download **`adb-mirror-v0.7.0-windows-x64.zip`** from the [**Latest Release**](https://github.com/Kokfu/adb-mirror/releases/latest) and extract it.

### Step 3: Run `install.ps1` (or Use Portably)
Right-click **`install.ps1`** → **Run with PowerShell** (or run in PowerShell):
```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1
```
Done! Double-click **`ADB Mirror`** on your **Desktop** (or Start Menu), and use `adb-mirror` from any new terminal.
*(For portable use without installing, simply double-click `adb-mirror-gui.exe` directly inside the extracted folder.)*

<details>
<summary><strong>Build from Source (Rust)</strong></summary>

```powershell
git clone https://github.com/Kokfu/adb-mirror.git
cd adb-mirror
cargo build --release
powershell -ExecutionPolicy Bypass -File .\install.ps1
```
</details>

---

## Quickstart Recipes

### 1. Non-Coder GUI Quickstart
1. Connect Android phone(s) via USB (with **USB Debugging** enabled) — or click **`Wi-Fi`** on any USB card once to go wireless.
2. Double-click **`ADB Mirror`** on your Desktop and click **`Mirror All`**.
3. Click **`Tile`** to snap all phone windows neatly into rows, **`Shot`** for instant PNGs, or drag & drop any **`.apk`** or file straight onto the ADB Mirror window to batch-install / push to every checked phone.
4. Click **`+ Add note / PIN`** on a card to save its lockscreen PIN (masked & encrypted locally via Windows DPAPI) so **`Unlock`** wakes and unlocks every phone in 1 click.

### 2. Real-Time Multi-Device Sync Control
1. Mirror 2 or more phones and keep their checkboxes ticked.
2. Toggle **`Sync Control: ON`** in the Sync Bar.
3. Click, long-press, swipe, scroll, right-click (**Back**), middle-click (**Home**), or type in **any** mirrored window — every gesture replicates across all other checked phones simultaneously via normalized coordinates (`0.0..1.0 × wm size`), even across mixed screen resolutions.

### 3. No-Code Visual Automations & Live Macro Recorder
1. Switch to the **`Automations`** tab and choose which phones to target in **`Run On:`** (saved per routine).
2. Either build with plain-English blocks (`+ Unlock`, `+ Website`, `+ App/Game` with 1-click **`Use Open App`** auto-detect, `+ Tap Text`, `+ If Text->Tap` popup skipper, `+ Wait Text`, `+ Scroll`, `+ Type`, `+ Button`, `+ Wait`, `+ Shot`) **or** click **`Record`** and interact with any mirrored phone window directly.
3. Optionally set **`Repeat` (`1x–20x`)**, schedule **`Every: 5m/15m/30m/60m`**, or **`Export` / `Import`** routines as JSON.

### 4. PowerShell Scripting, CLI & Screen Recording
Every subcommand supports `--json` and returns cleanly even when piped (`| ConvertFrom-Json`):

```powershell
# Environment & device diagnostics
adb-mirror doctor --json
adb-mirror status --json

# Mirror all phones side-by-side & record hardware-encoded MP4s (auto-suffixed per serial)
adb-mirror start --all --record session.mp4 --json
adb-mirror tile --json
adb-mirror stop --all --json                      # Gracefully closes via WM_CLOSE & finalizes MP4

# Size-independent multi-device automation from PowerShell
adb-mirror broadcast unlock --json
adb-mirror broadcast open-url "https://en.m.wikipedia.org/wiki/Rust_(programming_language)" --package chrome --json
adb-mirror broadcast wait-text "Rust" --timeout 15 --json
adb-mirror broadcast scroll up --json
adb-mirror broadcast click-text "Paradigms" --json

# Batch app & debugging helpers
adb-mirror install-apk app.apk --json
adb-mirror push-file sample.pdf --remote /sdcard/Download/ --json
adb-mirror ui-tree <serial> --json
adb-mirror logcat <serial> -n 80 --json
adb-mirror run "Browse Website & Scroll" --json
```

See **[examples/demo_browser_flow.ps1](./examples/demo_browser_flow.ps1)** for a complete multi-device walkthrough script.

### 5. Built-In MCP Server (Claude Desktop, Cursor, Antigravity & Codex)

**ADB Mirror** ships a zero-dependency pure-Rust **Model Context Protocol (MCP)** stdio server (`adb-mirror mcp`) exposing **20 typed tools**:

- **Read / Inspect (always allowed):** `list_devices`, `get_status`, `doctor`, `get_ui_tree`, `capture_screenshot` *(supports `inline_image: true` for native base64 PNG vision blocks)*, `current_app`, `read_logcat`, `list_automations`
- **Act / Mutate (protected by `PAUSED_BY_HUMAN`):** `start_mirror`, `stop_mirror`, `unlock_devices`, `tap_text`, `tap_position`, `scroll`, `type_text`, `press_key`, `open_url`, `launch_app`, `install_apk`, `run_automation`

> **Human Takeover Safety:** Click **`Pause Agents`** in the GUI (or run `adb-mirror agent-pause on`) anytime you want to use your phones uninterrupted. Read tools continue working, while any mutating MCP tool immediately receives a structured `PAUSED_BY_HUMAN` response.

<details open>
<summary><strong>Claude Desktop (<code>%APPDATA%\Claude\claude_desktop_config.json</code>) / Cursor / Antigravity</strong></summary>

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
</details>

<details>
<summary><strong>OpenAI Codex CLI (<code>~/.codex/config.toml</code>)</strong></summary>

```toml
[mcp_servers.adb-mirror]
command = "adb-mirror"
args = ["mcp"]
```
</details>

---

## Documentation & Community

- **[GUIDE.md](./GUIDE.md)** — Full user manual, lockscreen/Xiaomi HyperOS FAQ, Wi-Fi tuning, `scrcpy` shortcuts, and CLI reference
- **[CHANGELOG.md](./CHANGELOG.md)** — Release history
- **[CONTRIBUTING.md](./CONTRIBUTING.md)** — Architecture overview and contributor guide
- **[LICENSE](./LICENSE)** — MIT License
