<div align="center">

<img src="assets/brand/mirrorpilot-mark.svg" width="88" alt="">

# MirrorPilot

**See, control and automate all your Android phones from one small Windows app, and let AI agents help while you stay in charge.**

[**⬇ Download for Windows**](https://github.com/Kokfu/adb-mirror/releases/latest) · [Install](#install-in-3-steps) · [Features](#what-you-can-do) · [Compare](#how-it-compares) · [AI agents](#connect-an-ai-app) · [Guide](GUIDE.md)

[![Latest release](https://img.shields.io/github/v/release/Kokfu/adb-mirror?label=release)](https://github.com/Kokfu/adb-mirror/releases/latest)
[![CI](https://github.com/Kokfu/adb-mirror/actions/workflows/ci.yml/badge.svg)](https://github.com/Kokfu/adb-mirror/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Windows 10/11 x64](https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D6)

<img src="docs/assets/mirrorpilot-demo.gif" width="880" alt="MirrorPilot demo: mirror three phones, open Group Control and Automations, let an AI agent continue, then take over again.">

<sub>The real app with three demo phones (no personal data). <a href="docs/assets/mirrorpilot-demo.mp4">MP4 version</a></sub>

</div>

> **Formerly ADB Mirror.** Same project, new name. Your settings, phone names, PINs and automations carry over, and the `adb-mirror` command still works.

## Who it's for

| 📱 Everyday use | 🧪 Testing on many phones | 🤖 Developers & AI |
| :-- | :-- | :-- |
| Use your phone from your PC: type with a real keyboard, take screenshots, drop an APK or file on MirrorPilot to install or copy it. | Mirror 3, 10 or more phones, tap once and every phone follows, and run the same checks on all of them on a schedule. | Every command can answer in JSON for scripts. A built-in MCP server lets Claude, Cursor or Codex see and use the phones, with your permission. |

## Install in 3 steps

**You need:** Windows 10 or 11 (64-bit) and an Android phone (Android 5 or newer) with a USB cable or Wi-Fi.

1. **Get the phone tools** (free, once). In PowerShell:
   ```powershell
   winget install Genymobile.scrcpy Google.PlatformTools
   ```
   Or skip this: the app's setup guide has an **Install** button.
2. **Download MirrorPilot** from the [latest release](https://github.com/Kokfu/adb-mirror/releases/latest) (`mirrorpilot-vX.Y.Z-windows-x64.zip`), unzip it, then right-click **`install.ps1` → Run with PowerShell**. It installs for your user only (no admin), adds Start menu and desktop shortcuts, and appears in **Settings → Apps** for uninstalling.
   <br>Don't want to install? Double-click `mirrorpilot-gui.exe` in the unzipped folder.
3. **Open MirrorPilot and follow the setup guide.** It shows where USB debugging is on your phone's brand, and moves on by itself when the phone appears. Click **Mirror**.

> WinGet package `Kokfu.MirrorPilot` is coming soon: `winget install Kokfu.MirrorPilot`.

<details>
<summary>Check the download (SHA-256)</summary>

Each release has a `.sha256` file next to the zip. Compare it with:

```powershell
(Get-FileHash .\mirrorpilot-vX.Y.Z-windows-x64.zip -Algorithm SHA256).Hash
```
</details>

## What you can do

| | |
| :-: | :-: |
| <img src="docs/assets/screens/first-run-dark.png" width="420" alt="Setup guide with per-brand USB debugging steps"><br>**Guided first run**: per-brand steps, explains "unauthorized", no ADB knowledge needed | <img src="docs/assets/screens/devices-dark.png" width="420" alt="Devices page with three phones mirroring"><br>**All your phones in one list**: USB and Wi-Fi, battery, one-click mirror, screenshots |
| <img src="docs/assets/screens/group-control-dark.png" width="420" alt="Group Control page"><br>**Group control**: tap, swipe and type once, every ticked phone follows, even with different screen sizes | <img src="docs/assets/screens/automations-dark.png" width="420" alt="Automations page with a five-step routine"><br>**No-code automations**: build from plain steps or press Record; repeat or schedule them |
| <img src="docs/assets/screens/ai-agents-dark.png" width="420" alt="AI Agents page with pause banner and permission switches"><br>**AI agents, supervised**: copy-paste setup, agents start paused, permission switches, activity log | <img src="docs/assets/screens/settings-light.png" width="420" alt="Settings page in the light theme"><br>**Light and dark**: follows Windows, or pick one. Mirroring quality, Wi-Fi smoothing, auto-reconnect |

Also: Wi-Fi with a pairing code, screen recording, drag-and-drop APK install and file copy, encrypted phone PINs for one-click unlock, auto-reconnect, and a [command line](#command-line) for everything.

## How it compares

All of these use [scrcpy](https://github.com/Genymobile/scrcpy) to show the phone. Rows come from each project's own README; "Windows download" is the download size per GitHub Releases API, 2026-12-11 (not measured by us). Details, sources and method: **[docs/COMPARISON.md](docs/COMPARISON.md)**.

| | **MirrorPilot** | scrcpy | QtScrcpy | Escrcpy |
| :-- | :-: | :-: | :-: | :-: |
| Runs on | Windows | Win, Mac, Linux | Win, Mac, Linux | Win, Mac, Linux |
| Windows download | 2.9 MiB ¹ | 10.7 MiB | 30.9 MiB | 116–162 MiB |
| Built with | Rust (native) | C | C++ / Qt | Electron |
| Many phones, one input | ✅ | — | ✅ | ✅ |
| No-code automations | ✅ + recorder + schedule | — | — | ✅ incl. image matching |
| AI agents (MCP) | ✅ built-in server, take-over, permissions | — | — | ✅ in-app Copilot |
| JSON command line | ✅ | flags only | — | — |
| Game key mapping | — | — | ✅ | ✅ |
| Mirror inside the main window | — | n/a | — | ✅ |
| License | MIT, all free | Apache-2.0 | Apache-2.0 | Apache-2.0, some features paid |

¹ v0.7.0 zip; needs scrcpy + adb installed separately (step 1 above), about 13.6 MiB together.

**Pick something else if you need** Mac or Linux (all three others), gaming with keyboard and mouse (QtScrcpy, Escrcpy), automations that tap *images* (Escrcpy), or camera / virtual-display mirroring (scrcpy itself).

### Why MirrorPilot

- **Small and native.** 5.0 MiB app, 42 MiB memory when idle, window ready in a quarter of a second. No browser engine inside.
- **AI agents with a human in charge.** Agents start paused, can be limited to certain actions and phones, and every action is logged. One click takes over.
- **Automations for people, scripts for developers.** The same automation runs from a button, a schedule, the command line or an AI agent.
- **Free, MIT, no paid tier**, no account, no telemetry.

<details>
<summary><b>Measured numbers and how</b></summary>

Measured 2026-12-11 on Windows 11 Pro (x64) with [`scripts/Measure-Desktop.ps1`](scripts/Measure-Desktop.ps1) (7 runs, empty profile, no phones). Raw data: [`docs/benchmarks/`](docs/benchmarks/).

| What | Result |
| :-- | --: |
| App on disk (GUI + CLI) | 5.0 MiB (3.5 + 1.5) |
| Memory when idle (private) | 42 MiB median |
| Process start → window responds | 248 ms median (215–328) |
| Each mirrored phone (separate scrcpy process) | ≈ 62 MiB, from the v0.7.0 test with 3 Wi-Fi phones |
| Group control, per tap over Wi-Fi | 26–39 ms average on 3 phones (v0.7.0 test) vs 120–1,229 ms with plain `adb shell input` |

Not measured: memory and disk use of the other apps (we'd need to download and run them on the same PC). They're left out rather than estimated.
</details>

## Connect an AI app

**Easiest:** open **AI Agents** in MirrorPilot, pick your app, click **Copy**, paste where it says, then **Test connection**. The app fills in the full path for you.

<details>
<summary>Claude Desktop / Cursor (JSON)</summary>

Claude Desktop → Settings → Developer → Edit Config (`%APPDATA%\Claude\claude_desktop_config.json`). Cursor → Settings → MCP (`%USERPROFILE%\.cursor\mcp.json`).

```json
{
  "mcpServers": {
    "mirrorpilot": { "command": "mirrorpilot", "args": ["mcp"] }
  }
}
```
</details>

<details>
<summary>Claude Code</summary>

```powershell
claude mcp add mirrorpilot -- mirrorpilot mcp
```
</details>

<details>
<summary>Codex (<code>%USERPROFILE%\.codex\config.toml</code>)</summary>

```toml
[mcp_servers.mirrorpilot]
command = "mirrorpilot"
args = ["mcp"]
```
</details>

**You stay in charge.** New installs start with agents **paused**: they can list phones and read screens, but every tap, key, install or automation is refused (`PAUSED_BY_HUMAN`) until you click **Let agents continue**. **Take over** pauses them again, from any page. The AI Agents page also limits what agents may do and on which phones, and shows every action they took.

20 tools: `list_devices`, `get_status`, `doctor`, `get_ui_tree`, `capture_screenshot`, `current_app`, `read_logcat`, `list_automations` (read-only), and `start_mirror`, `stop_mirror`, `unlock_devices`, `tap_text`, `tap_position`, `scroll`, `type_text`, `press_key`, `open_url`, `launch_app`, `install_apk`, `run_automation`.

## Command line

Everything the app does is also a command. Add `--json` for output that PowerShell can read (`| ConvertFrom-Json`).

```powershell
mirrorpilot doctor --json                       # are adb, scrcpy and the phones OK?
mirrorpilot status --json
mirrorpilot start --all --record session.mp4    # mirror and record every phone
mirrorpilot broadcast unlock
mirrorpilot broadcast click-text "Allow"
mirrorpilot run "Morning app check" --json
```

Full list: `mirrorpilot --help` or the [guide](GUIDE.md). The old `adb-mirror` command does the same.

## Questions

<details><summary><b>My phone shows as "unauthorized".</b></summary>

Unlock the phone and look for **Allow USB debugging?** Tick *Always allow from this computer* and tap **Allow**. No prompt? Unplug and replug, or turn USB debugging off and on.
</details>

<details><summary><b>I see the screen but taps don't work (Xiaomi / Redmi / POCO).</b></summary>

Turn on Developer options → **USB debugging (Security settings)** as well, then restart the phone once.
</details>

<details><summary><b>Can I use Wi-Fi instead of a cable?</b></summary>

Yes. Plug in once and choose **⋯ → Switch to Wi-Fi** on the phone's card, then unplug. On Android 11+, **Add device → Pair with code** works without a cable. If it feels laggy, turn on **Smoother over Wi-Fi** in Settings.
</details>

<details><summary><b>Do I need to root the phone or install an app on it?</b></summary>

No. USB debugging is enough. scrcpy leaves nothing installed on the phone.
</details>

<details><summary><b>How many phones can it handle?</b></summary>

The app uses about 42 MiB; each mirrored phone adds a scrcpy window of roughly 60 MiB and about 4 Mbit/s on Wi-Fi. Ten phones are fine on a normal PC. For more, use powered USB hubs and lower the size in Settings, or run automations without mirror windows (`mirrorpilot run`).
</details>

<details><summary><b>Is my data sent anywhere?</b></summary>

No. No account and no telemetry. MirrorPilot talks only to your phones through adb. Saved PINs and notes are encrypted with Windows DPAPI for your Windows account. See [SECURITY.md](SECURITY.md).
</details>

<details><summary><b>How do I uninstall?</b></summary>

**Settings → Apps → MirrorPilot → Uninstall**, or run `uninstall.ps1` from the install folder. It asks before deleting your settings and automations; screenshots are never deleted.
</details>

More in the **[guide](GUIDE.md)**: every setting, keyboard shortcuts inside mirror windows, Wi-Fi tips, and the full command list.

## More

- **[GUIDE.md](GUIDE.md)**: full manual and troubleshooting
- **[docs/COMPARISON.md](docs/COMPARISON.md)**: comparison with sources and method
- **[CHANGELOG.md](CHANGELOG.md)**: what changed in each release
- **[CONTRIBUTING.md](CONTRIBUTING.md)**: build from source (`cargo build --release`), architecture, how to help
- **[SECURITY.md](SECURITY.md)**: report a vulnerability privately
- **[LICENSE](LICENSE)**: MIT

MirrorPilot is built on [scrcpy](https://github.com/Genymobile/scrcpy) by Genymobile and Google's [Android platform tools](https://developer.android.com/tools/releases/platform-tools). It isn't affiliated with Google or Genymobile.
