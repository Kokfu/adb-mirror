# MirrorPilot compared with scrcpy, QtScrcpy and Escrcpy

Checked on **2026-12-11**. Every row comes from a measurement described below or from the other project's own README at that date. If something is missing from a README, the table says **not listed** rather than guessing. Corrections are welcome: open an issue with a link.

All four tools use [scrcpy](https://github.com/Genymobile/scrcpy) to show and control the phone. MirrorPilot runs scrcpy for you and adds a device manager, group control, automations and an AI-agent connection around it.

## Download size (per GitHub Releases API, 2026-12-11)

The size of the official Windows x64 download in each project's latest GitHub release, as reported by the GitHub Releases API (`size` of the release asset) on 2026-12-11. We didn't download or run these files, so these are the publishers' listed sizes, not our measurements.

| Tool (version) | Windows x64 file | Download size per GitHub Releases API | Includes adb + scrcpy? |
| :-- | :-- | --: | :-: |
| **MirrorPilot** (as ADB Mirror v0.7.0) | `adb-mirror-v0.7.0-windows-x64.zip` | **2.9 MiB** | No: install with `winget install Genymobile.scrcpy Google.PlatformTools` (the app offers a button) |
| scrcpy v5.0.1 | `scrcpy-win64-v5.0.1.zip` | 10.7 MiB | Yes |
| QtScrcpy v4.2.1 | `QtScrcpy-win-x64-v4.2.1.zip` | 30.9 MiB | Yes |
| Escrcpy v3.3.1 | `Escrcpy-3.3.1-win-x64.zip` | 162.2 MiB | Yes |
| Escrcpy v3.3.1 | `Escrcpy-3.3.1-win-setup-x64.exe` | 116.4 MiB | Yes |

To compare like with like: **MirrorPilot + the scrcpy download ≈ 13.6 MiB**.

## MirrorPilot itself (measured)

Measured on 2026-12-11 on Windows 11 Pro (10.0.26300, x64) with `scripts/Measure-Desktop.ps1 -Samples 7` on a release build of the MirrorPilot redesign (commit `d5c589b`; simulated: empty profile, no phones). Raw numbers: [`benchmarks/2026-12-11-desktop.json`](benchmarks/2026-12-11-desktop.json). The README's [Measurements](../README.md#measurements) section has a second, larger run (3 × 9 samples, renamed programs) with 45 MiB idle memory (its timings were taken on a busy PC; a quieter run measured 284 ms start-up). The README and landing page quote that run.

| What | Result | How |
| :-- | --: | :-- |
| Programs on disk | **5.76 MiB**: GUI 3.5 MiB + CLI 1.5 MiB + 0.8 MiB for the two `adb-mirror` launchers | file sizes of the `.exe` files |
| Both files zipped | 2.2 MiB | `Compress-Archive` |
| Memory while idle | **42 MiB** private (median of 7) | first-run screen, no phones, 2.5 s after start |
| Time until the window responds | **248 ms** median (215–328) | process start → `WaitForInputIdle` |
| Each mirrored phone | ≈ 62 MiB extra | separate `scrcpy` process; v0.7.0 measurement with 3 Wi-Fi phones (257 MiB total for GUI + 3 phones + adb) |
| Group control delay | 26–39 ms average per tap | v0.7.0 measurement over Wi-Fi on 3 phones (Xiaomi 11T, OPPO A76, Huawei nova 2i), `monkey --port` fast path vs 120–1,229 ms with `adb shell input` |

**Not measured:** memory and unpacked size of the other tools. That needs their releases downloaded and run on the same PC; until then, any number for them is an estimate and we don't print one.

## Features (from each project's README)

| | **MirrorPilot** | scrcpy | QtScrcpy | Escrcpy |
| :-- | :-: | :-: | :-: | :-: |
| Runs on | Windows x64 | Windows, macOS, Linux | Windows, macOS, Linux | Windows, macOS, Linux |
| Built with | Rust (native) | C | C++ / Qt | Electron / Vue |
| License | MIT | Apache-2.0 | Apache-2.0 | Apache-2.0 ¹ |
| List of all your phones | Yes | No (one window per phone) | Yes | Yes |
| One input to many phones (group control) | Yes | No | Yes | Yes |
| Mirror shown inside the app window | No (separate windows) | — | No | Yes ("Inset Mirror") |
| Wi-Fi connection | Yes (connect + pairing code) | Yes | Yes | Yes, plus LAN auto-discovery |
| Sound from the phone | Yes (via scrcpy, Android 11+) | Yes (Android 11+) | Yes (Android 10+, via sndcpy) | Not listed |
| Screen recording | Yes (CLI `--record`) | Yes | Yes | Not listed |
| Game key mapping (keyboard → touch) | **No** | No (HID keyboard/mouse/gamepad) | **Yes** | **Yes** |
| No-code automations | Yes (step builder + recorder) | No | No | Yes (visual workflow) |
| Find-and-tap by **image** | **No** (by text only) | No | No | **Yes** |
| Run automations on a schedule | Yes | No | No | Not listed |
| AI agents can use the phones | Yes: built-in MCP server, 20 tools, for Claude, Cursor, Codex, … | No | No | Yes: in-app "Copilot" built on MCP |
| Human take-over / agent permissions | Yes (pause button, per-action switches, phone limit, activity log) | — | — | Not listed |
| Command line with JSON output | Yes (`--json` on every command) | Command-line flags, no JSON | No | No |
| Camera / virtual display | Not in the app (scrcpy can) | Yes | Not listed | Not listed |
| Project age / popularity (GitHub stars) | New (0) | 157k | 33.2k | 12.6k |

¹ Escrcpy's README: "some advanced features come from the private extension repository EscrcpyX and are offered on a paid basis."

Sources: [scrcpy README](https://github.com/Genymobile/scrcpy/blob/master/README.md) · [QtScrcpy README](https://github.com/barry-ran/QtScrcpy/blob/dev/README.md) · [Escrcpy README](https://github.com/viarotel-org/escrcpy/blob/main/README.md). Stars and release files from the GitHub API, 2026-12-11.

## Where the others are better

- **Mac and Linux.** MirrorPilot is Windows-only. scrcpy, QtScrcpy and Escrcpy run on all three.
- **Games.** QtScrcpy and Escrcpy map keyboard and mouse to touches (e.g. for shooters). MirrorPilot doesn't.
- **Image-based automation.** Escrcpy can find a picture on screen and tap it. MirrorPilot finds buttons by their text, which fails on apps or games that draw their own buttons.
- **Everything in one window.** Escrcpy shows phones inside its window. MirrorPilot opens one scrcpy window per phone (it can tile them).
- **Maturity.** scrcpy has years of releases and a very large community. MirrorPilot is new.
- **Raw scrcpy features** such as camera mirroring and virtual displays are available in scrcpy itself but not yet as buttons in MirrorPilot.

## Where MirrorPilot is different

- **Small and native.** Under 6 MiB of programs; no browser engine inside.
- **AI agents with a human in charge.** Any MCP app (Claude Desktop, Claude Code, Cursor, Codex, Antigravity) can see and control your phones. New installs start with agents paused. One click takes over. Switches limit what agents may do and on which phones, and every action is logged.
- **Automations without code**, with a recorder and a scheduler, and the same automations available from the command line and to agents.
- **Scriptable.** Every CLI command can print JSON for PowerShell or other tools.
- **Free, MIT licence, no paid tier.**
