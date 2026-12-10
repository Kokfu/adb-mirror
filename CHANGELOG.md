# Changelog

All notable changes to **ADB Mirror** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.7.0] - 2026-12-10

### Added
- **Multi-device MP4/MKV screen recording (`adb-mirror start --record <path>`)** — forwards native zero-overhead hardware recording to `scrcpy`, automatically suffixing `<stem>_<serial>.<ext>` when recording multiple devices concurrently.
- **Native MCP Vision support (`inline_image: true` on `capture_screenshot`)** — optionally returns a base64 `image/png` MCP content block alongside the saved PNG path so vision-capable AI clients (Claude Desktop, Cursor, Antigravity, Codex) can inspect phone screens directly.
- **Landscape scroll option in MCP `scroll` tool** (`landscape: true`).
- **Multi-row work-area-aware window tiling** (`adb-mirror tile`) — queries Windows `SPI_GETWORKAREA` and wraps mirrored windows cleanly across rows instead of running off-screen with 4–10+ devices.
- **Open-source community files** — added `CHANGELOG.md`, `CONTRIBUTING.md`, and GitHub Issue templates (`.github/ISSUE_TEMPLATE/`).

### Fixed
- **Fixed piped CLI / AI-agent stdout hangs on Windows** — added a Win32 `NoInheritStdHandlesGuard` + `CREATE_NEW_PROCESS_GROUP` around detached `scrcpy` and `adb-mirror-gui` spawns so commands like `adb-mirror start --all --json | ConvertFrom-Json`, Python `subprocess`, and MCP stdio return immediately instead of waiting for detached mirror windows to close.
- **Fixed `scrcpy` graceful shutdown (`WM_CLOSE` before `TerminateProcess`)** — stopping mirrors via GUI or `adb-mirror stop` now cleanly finalizes `--record` MP4/MKV trailers, disconnects `scrcpy-server`, and restores Android stay-awake state.
- **Fixed `monkey --port` Sync Control fast-path boot timeout & port hygiene** — extended boot handshake from 720 ms to 2.4 s (unlocking 3.4×–35× lower input latency on OPPO ColorOS, Huawei EMUI, and Xiaomi HyperOS over Wi-Fi), added free-port verification, cleaned up `adb forward --remove` on failure, and switched swipe pacing to deadline-based timing.
- **Fixed Interval Scheduler on GUI restart** — seeded `schedule_last_run` on startup and JSON import so saved `Every: 5m/15m/30m/60m` automations fire reliably across restarts.
- **Fixed MCP `run_automation` device filtering** — now honors each routine's saved `Run On:` (`excluded_serials`) selection when explicit `serials` are omitted.
- **Hardened shell/protocol inputs & concurrency** — validated Android package names and keycodes, stripped `\r`/`\n` in `escape_adb_input_text` and `MonkeyConn::type_text`, verified PNG magic bytes in `capture_screenshot`, made `atomic_write` thread-safe across concurrent writes, parallelized `AutomationStep::Screenshot`, and added strict `on`/`off` validation to `adb-mirror agent-pause`.
- **GUI live sync** — refreshed `adb`/`scrcpy` readiness and CLI-updated aliases/notes automatically on background device polls, and updated CI release packaging to include `examples/`.

## [0.6.0] - 2026-04-12

### Added
- **Built-in pure-Rust MCP stdio server (`adb-mirror mcp`)** exposing 20 typed tools + **Human Takeover** (`Pause Agents` / `PAUSED_BY_HUMAN` guard for mutating tools).
- **Ultra-fast `monkey --port` TCP Sync Control fast-path** with automatic fallback to serial `adb shell` pipes.
- **Live Battery % & charging badges** on device cards, **drag-and-drop batch APK install & file push**, **Windows DPAPI encryption** (`CryptProtectData`) for saved Notes/PINs, **single-instance GUI focus lock**, **1-click WinGet setup**, and **WinGet manifest** (`winget/Kokfu.ADBMirror.yaml`).
- **Conditional (`If Text -> Tap`), scheduled (`Every: 5m–60m`), and Export/Import JSON automations**.
- **Diagnostics & developer CLI commands**: `doctor`, `ui-tree`, `install-apk`, `stop-app`, `clear-app`, `push-file`, `logcat`, `agent-pause`.

## [0.5.0] - 2026-04-11

### Added
- Per-automation **`Run On:` device selector** (saved per routine and respected by CLI).
- Smart **`Wake & Unlock`** automation step & broadcast command (`adb-mirror broadcast unlock`) using each phone's saved local Note/PIN.

## [0.4.1] - 2026-04-11

### Added
- 1-click **`Use Open App`** foreground app auto-detector (`adb-mirror current-app`).
- Multi-device RAM scaling guide (1 to 30 devices).

## [0.4.0] - 2026-04-10

### Added
- **No-Code Visual `Automations` tab** with starter templates, live **Macro Recorder**, phone package picker, repeat loops, and `adb-mirror automations` / `adb-mirror run` CLI.
- Edge-clamped Sync Control swipes, per-device serial `adb shell` pipes, mouse-wheel coalescing, Chrome Dual-Apps `--user 0` `open-url`, size-independent `click-text` / `wait-text`, and `examples/demo_browser_flow.ps1`.

## [0.3.0] - 2026-04-09

### Added
- Per-device masked Notes/PINs, side-by-side **`Tile`** windows, inline `scrcpy` shortcuts cheatsheet, **Auto-Reconnect** on Xiaomi HyperOS lockscreen unlock drops, unit tests, MIT license, and GitHub Actions CI/CD.

## [0.2.0] - 2026-04-08

### Added
- Custom device nicknames (`Rename`), real-time multi-device **Sync Control**, **Wi-Fi Auto-Optimize**, Android 11+ **Wireless Pairing**, **Saved Wi-Fi** quick-reconnect pills, **HID keyboard (`--keyboard=uhid`)**, non-overlapping `--port` allocation, and **`Shots`** folder shortcut.

## [0.1.0] - 2026-04-07

### Added
- Initial native Rust Windows GUI (`adb-mirror-gui.exe`) and structured JSON CLI (`adb-mirror.exe`) for concurrent multi-device `scrcpy` mirroring.
