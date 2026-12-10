# MirrorPilot

*Formerly **ADB Mirror**. Your settings, device names, saved PINs and automations carry over, and the `adb-mirror` command keeps working.*

[![CI & Release](https://github.com/Kokfu/adb-mirror/actions/workflows/ci.yml/badge.svg)](https://github.com/Kokfu/adb-mirror/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Kokfu/adb-mirror)](https://github.com/Kokfu/adb-mirror/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE)
[![Platform: Windows x64](https://img.shields.io/badge/Platform-Windows%20x64-0078D6.svg)](https://github.com/Kokfu/adb-mirror/releases/latest)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)
[![MCP Server: 20 Tools](https://img.shields.io/badge/MCP%20Server-20%20Tools-7C3AED.svg)](#5-ai-agents-built-in-mcp-server)

**Mirror. Control. Automate.** MirrorPilot is a small native Windows app for one Android phone or a whole bench of them. It mirrors several phones at once (powered by [`scrcpy`](https://github.com/Genymobile/scrcpy)), controls them together, runs no-code automations, and lets AI apps such as Claude use your phones through a built-in MCP server that you can pause, limit and watch.

- **Small:** about 5.76 MB of programs, with no Electron, Chromium, Node or Qt. Idle memory is about 45 MB.
- **Many phones at once:** USB or Wi-Fi, mixed brands and screen sizes. Group Control repeats each tap, swipe and keystroke on every selected phone.
- **No-code automations:** build from plain steps (Unlock, Website, App or game, Tap text, Wait for text, Scroll, Type…) or record them from a mirrored window. Run on a schedule.
- **AI agents under your supervision:** agents start paused on a new install. You choose what they may do and on which phones, see every action in the activity log, and can take over at any moment.
- **Private:** device PINs are encrypted with Windows DPAPI and everything stays on your PC.

> More help, including lock-screen and HyperOS tips, Wi-Fi tuning and keyboard shortcuts, is in **[GUIDE.md](./GUIDE.md)**. Release history is in **[CHANGELOG.md](./CHANGELOG.md)**.

---

## Install (Windows 10/11, x64)

**1. Get the phone tools** (`scrcpy` and `adb`, both free). MirrorPilot's setup guide can do this for you, or run:
```powershell
winget install Genymobile.scrcpy Google.PlatformTools
```

**2. Download** `mirrorpilot-vX.Y.Z-windows-x64.zip` from the [latest release](https://github.com/Kokfu/adb-mirror/releases/latest) and extract it.

**3. Install:** right-click **`install.ps1`** → **Run with PowerShell**, or:
```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1
```
This puts MirrorPilot in `%LOCALAPPDATA%\Programs\MirrorPilot`, adds Start menu and Desktop shortcuts, and adds `mirrorpilot` to your PATH. It also adds MirrorPilot to **Settings › Apps**. No admin rights are needed. To run without installing, double-click `mirrorpilot-gui.exe` in the extracted folder.

**Uninstall:** use **Settings › Apps › MirrorPilot › Uninstall**, or run `uninstall.ps1` from the install folder. It removes only the programs, shortcuts and PATH entry. It asks before deleting your data, and keeps the data unless you type `YES`. Use `-KeepData` or `-RemoveData` to answer in advance. Screenshots are never deleted.

**Where things live**

| What | Where |
| :--- | :--- |
| Programs | `%LOCALAPPDATA%\Programs\MirrorPilot\` (`mirrorpilot.exe`, `mirrorpilot-gui.exe`, plus the `adb-mirror*.exe` launchers) |
| Your data (settings, device names, encrypted PINs, automations, agent permissions and activity log) | `%LOCALAPPDATA%\adb-mirror\`. The folder name is unchanged from ADB Mirror, so nothing has to move. |
| Window size and theme | `%APPDATA%\ADB Mirror\` |
| Screenshots | `Pictures\ADB Mirror\` |

**Coming from ADB Mirror 0.7?** Run the new `install.ps1`. It replaces only the old program files (`adb-mirror.exe`, `adb-mirror-gui.exe`, `adb-mirror.ico`) in the data folder, along with the old "ADB Mirror" shortcuts and PATH entry. Your data stays where it is.

<details>
<summary><strong>Build from source (Rust)</strong></summary>

```powershell
git clone https://github.com/Kokfu/adb-mirror.git
cd adb-mirror
cargo build --release
powershell -ExecutionPolicy Bypass -File .\install.ps1
```
</details>

### `adb-mirror` still works

The old commands are installed next to the new ones as small launchers. `adb-mirror` and `adb-mirror-gui` start MirrorPilot with the same arguments, so your scripts, shortcuts and AI app configs keep working unchanged. Through `adb-mirror` you get the same output, `--json` keys, exit codes and MCP tool names as before. We compared v0.7.0 and the new launcher on 22 commands and on the MCP tool list, and found no differences. New setups should use `mirrorpilot`.

---

## Quickstart

### 1. First phone
Open MirrorPilot. On a new install a four-step guide shows you how to get the phone tools, turn on USB debugging (with tips for Xiaomi/Redmi, Samsung, OPPO/OnePlus, Huawei/Honor and other brands), connect and see your screen. You can reopen the guide from **Settings**.

### 2. Many phones: Group Control
Mirror two or more phones, open **Group Control** and turn it on. Each tap, long-press, swipe, scroll, Back (right-click), Home (middle-click) and keystroke in any mirrored window is repeated on every selected phone. Positions are scaled to each screen, so mixed resolutions work.

### 3. Automations
In **Automations**, tick the phones under **Run on**. Then add steps (Unlock, Website, App or game, Tap text, Tap if shown, Wait for text, Scroll, Type, Key, Wait, Screenshot), or click **Record** and use a mirrored window. You can set **Repeat** and **Run every** (5–60 min), and **Export** or **Import** automations as JSON.

### 4. Command line and scripts
Every command supports `--json` and returns cleanly when piped (`| ConvertFrom-Json`):

```powershell
mirrorpilot doctor --json
mirrorpilot status --json

mirrorpilot start --all --record session.mp4 --json   # one MP4 per phone
mirrorpilot tile --json
mirrorpilot stop --all --json                         # closes cleanly and finishes the MP4s

mirrorpilot broadcast unlock --json
mirrorpilot broadcast open-url "https://en.m.wikipedia.org/wiki/Rust_(programming_language)" --package chrome --json
mirrorpilot broadcast wait-text "Rust" --timeout 15 --json
mirrorpilot broadcast click-text "Paradigms" --json

mirrorpilot install-apk app.apk --json
mirrorpilot ui-tree <serial> --json
mirrorpilot run "Browse Website & Scroll" --json
```

See **[examples/demo_browser_flow.ps1](./examples/demo_browser_flow.ps1)** for a complete multi-phone script.

### 5. AI agents: built-in MCP server

`mirrorpilot mcp` is a Model Context Protocol server (stdio) with **20 tools**:

- **See phones and screens:** `list_devices`, `get_status`, `doctor`, `get_ui_tree`, `capture_screenshot` (`inline_image: true` returns the PNG to vision-capable apps), `current_app`, `read_logcat`, `list_automations`
- **Control phones:** `start_mirror`, `stop_mirror`, `unlock_devices`, `tap_text`, `tap_position`, `scroll`, `type_text`, `press_key`, `open_url`, `launch_app`
- **Install apps and run automations:** `install_apk`, `run_automation`

You stay in charge from the **AI Agents** page:

- **Paused until you allow it.** On a new install, agents start paused. While paused, the "see" tools still work, and every other tool returns `PAUSED_BY_HUMAN`. **Take over** pauses agents at any moment. If the pause setting can't be read, MirrorPilot treats agents as paused.
- **Permissions.** Separate switches for *Control phones* and *Install apps & run automations*, plus an optional list of the only phones agents may use. A blocked call returns `NOT_PERMITTED` or `PHONE_NOT_ALLOWED`.
- **Activity log.** Shows which app is connected and every action it took. Typed text is logged only as its length.
- **Setup.** Ready-to-paste configs for Claude Desktop, Claude Code, Cursor, Codex and Antigravity, with the full path to the program, plus a **Test connection** button.

<details open>
<summary><strong>Claude Desktop / Cursor / Antigravity (JSON)</strong></summary>

```json
{
  "mcpServers": {
    "mirrorpilot": {
      "command": "mirrorpilot",
      "args": ["mcp"]
    }
  }
}
```
</details>

<details>
<summary><strong>Claude Code</strong></summary>

```powershell
claude mcp add --scope user mirrorpilot -- mirrorpilot mcp
```
</details>

<details>
<summary><strong>OpenAI Codex CLI (<code>~/.codex/config.toml</code>)</strong></summary>

```toml
[mcp_servers.mirrorpilot]
command = "mirrorpilot"
args = ["mcp"]
```
</details>

Existing configs that use `"command": "adb-mirror"` keep working.

---

## How it fits together

```mermaid
flowchart LR
    Human["You"] --> GUI["mirrorpilot-gui.exe<br/>(native Rust / egui)"]
    Agents["AI apps & scripts<br/>(Claude · Cursor · Codex · Antigravity · PowerShell)"] --> CLI["mirrorpilot.exe<br/>(CLI --json & MCP stdio)"]
    Legacy["adb-mirror.exe / adb-mirror-gui.exe<br/>(launchers for old scripts & configs)"] -.-> CLI
    Legacy -.-> GUI

    GUI <--> State["Shared local state<br/>%LOCALAPPDATA%\adb-mirror\<br/>config.json (DPAPI PINs) · automations.json<br/>agent_pause.json · agent_permissions.json · agent_activity.jsonl"]
    CLI <--> State

    GUI --> Sync["Group Control engine<br/>Win32 hooks + monkey --port TCP<br/>(fallback: adb shell input)"]
    GUI --> Scrcpy["scrcpy windows<br/>one per phone · --record"]
    CLI --> Scrcpy
    CLI --> ADB["Parallel adb workers<br/>uiautomator · screencap · apk · logcat"]

    Sync --> Phones["Android phones<br/>(USB & Wi-Fi)"]
    Scrcpy --> Phones
    ADB --> Phones
```

---

## How it compares

Only MirrorPilot's row is measured; see [Measurements](#measurements). The other rows come from each project's own descriptions and haven't been re-tested here. Their sizes and memory use, marked *est.*, are **estimates**, not measurements.

| Tool | Platforms | Built with | Size on disk / idle memory | Many phones at once | No-code automations | Built-in MCP for AI agents | `--json` CLI | License |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **MirrorPilot** | Windows | Rust (native) | **5.76 MB / 45 MB** (measured) | Yes (Group Control) | Yes (builder, recorder, schedule) | Yes: 20 tools, paused by default, permissions, activity log | Yes | Free (MIT) |
| `scrcpy` | Windows, macOS, Linux | C / SDL2 | est. ~8 MB / ~60 MB per phone | One window per phone, no group control | No | No | No (flags only) | Free (Apache-2.0) |
| QtScrcpy | Windows, macOS, Linux | C++ / Qt | est. ~50–80 MB / ~90–150 MB | Yes (group control) | Key-mapping scripts (games) | No | No | Free (Apache-2.0) |
| Escrcpy | Windows, macOS, Linux | Electron | est. ~180–300 MB / ~250–450 MB | Yes (group control) | Yes (workflows, AI copilot) | Copilot / MCP | No | Free (Apache-2.0) |
| Scrcpy-GUI, `scrcpy_buddy` | Windows, macOS, Linux | Electron / Flutter | est. ~50–200 MB / ~100–300 MB | No | Profiles only | No | No | Free (MIT / GPL) |
| Porthole | **macOS only** | Swift | est. small (native) | No | No | No | No | Free (OSS) |
| OmaDroid | **Linux (Omarchy) only** | Native | est. small (native) | No | No | No | No | Free (OSS) |
| `ws-scrcpy` | Any browser (Node.js server) | Node.js / Web | est. Node + browser | Several tabs | No | No | No | Free (MIT) |
| Vysor | Windows, macOS, Linux, Chrome | Proprietary | est. ~150–250 MB / ~200–400 MB | Pro (sharing) | No | Pro | Limited | Freemium |

---

## Measurements

Every figure says how it was measured: **simulated** (no phones, empty profile) or **real devices** (three phones over Wi-Fi).

### This build (Windows 11 x64; simulated: empty profile, no phones; 3 alternating runs × 9 samples, medians)

Sizes and memory are in MiB (1 MB here = 1,048,576 bytes). The PC was busy during this run, so the absolute times are high. Compare the two columns rather than the raw milliseconds. In a quieter run of the same GUI code, start-up measured 273 ms (v0.7.0) against 284 ms.


| Metric | ADB Mirror v0.7.0 | MirrorPilot | Change |
| :--- | :---: | :---: | :---: |
| Programs on disk | 5.96 MB (2 files) | 5.76 MB (4 files, including the two `adb-mirror` launchers) | −3.5% |
| GUI idle private memory | 46.0 MB | 45 MB | −2.2% |
| GUI start to responsive window | 814 ms | 843 ms | +3.5% |
| CLI `--version` | 95 ms | 85 ms | −10% |
| Extra start-up time when called as `adb-mirror` (the launcher starts `mirrorpilot`) | n/a | about +40 ms | |

### Real devices (measured on ADB Mirror v0.7.0; the engine is unchanged in MirrorPilot)

Windows 11 x64 with three phones over Wi-Fi: OPPO A76 (720×1612, Android 13), Huawei nova 2i (1080×2340, Android 10) and Xiaomi 11T (1080×2400, Android 14). Tools: `scrcpy` 4.1, `adb` 1.0.41.

| Metric | Result |
| :--- | :---: |
| 3 phones mirrored + GUI + adb, total private memory | 257.0 MB (50.2 GUI + 186.7 for 3× `scrcpy` + 20.1 `adb`) |
| Headless automation (`run`), total memory | ~15 MB |

**Group Control input delay** (`monkey --port` fast path vs `adb shell input`, over Wi-Fi):

| Phone | Fast path | `adb shell input` | Speed-up |
| :--- | :---: | :---: | :---: |
| Xiaomi 11T (Android 14, HyperOS) | 25.8 ms avg (20.4 min) | 120.0 ms | 4.7× |
| Huawei nova 2i (Android 10, EMUI) | 34.9 ms avg (19.8 min) | 1,228.8 ms | 35.2× |
| OPPO A76 (Android 13, ColorOS) | 39.4 ms avg (18.3 min) | 134.2 ms | 3.4× |

**Scaling estimate** (not measured beyond 3 phones): total private memory ≈ 70 MB (GUI + adb) + N × 62 MB at 1024 px, or N × 45 MB at 800 px / 30 fps. That is about 690 MB for 10 phones and 1.9 GB for 30. Each phone streams about 4 Mbps, so use 5 GHz Wi-Fi or powered USB hubs for large benches.

---

## Documentation & community

- **[GUIDE.md](./GUIDE.md)**: user manual, lock-screen and HyperOS FAQ, Wi-Fi tuning, `scrcpy` shortcuts, CLI reference
- **[CHANGELOG.md](./CHANGELOG.md)**: release history
- **[CONTRIBUTING.md](./CONTRIBUTING.md)**: code layout and contributor guide
- **[LICENSE](./LICENSE)**: MIT
