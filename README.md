# ADB Mirror

Lightweight, native Rust GUI & agent-friendly CLI for concurrent multi-device Android screen mirroring powered by `scrcpy` and `adb`.

> See **[GUIDE.md](./GUIDE.md)** for the full step-by-step user guide, `scrcpy` shortcuts, wireless setup, and AI agent instructions.

## Features

- **Zero-console native Windows GUI** (`adb-mirror-gui.exe`): instant startup, low RAM, auto-refreshing device list (USB, Wi-Fi, Emulator), 1-click **Mirror / Stop**, **Mirror All / Stop All**, 1-click USB-to-Wi-Fi switch, quick screenshot, and saved preferences.
- **Concurrent multi-device support**: spawns independent `scrcpy` windows with device titles and automatic staggered positions, tracking live PIDs in `%LOCALAPPDATA%\adb-mirror\sessions.json`.
- **Agent-friendly CLI** (`adb-mirror.exe`): shares the exact same session state as the GUI, supports `--json` on every command, and never blocks when starting mirrors.

## CLI Reference (Humans & AI Agents)

Add `--json` to any command for structured machine-readable output.

```powershell
# List connected ADB devices + mirroring status
adb-mirror list --json

# Full status (tool paths, devices, active mirror sessions)
adb-mirror status --json

# Mirror all online devices concurrently
adb-mirror start --all --json

# Mirror specific devices concurrently with custom options
adb-mirror start SERIAL1 SERIAL2 --always-on-top --max-size 1280 --max-fps 60 --json

# Stop one device or all active mirrors
adb-mirror stop SERIAL1 --json
adb-mirror stop --all --json

# Wireless ADB helpers
adb-mirror wireless SERIAL1 --port 5555 --json
adb-mirror connect 192.168.1.50:5555 --json
adb-mirror disconnect 192.168.1.50:5555 --json

# Fast PNG screenshot capture
adb-mirror screenshot SERIAL1 --out screen.png --json

# Open the native GUI window
adb-mirror gui
```

## State & Logs

- Config: `%LOCALAPPDATA%\adb-mirror\config.json`
- Active sessions: `%LOCALAPPDATA%\adb-mirror\sessions.json`
- Per-device `scrcpy` logs: `%LOCALAPPDATA%\adb-mirror\logs\<serial>.log`
- Default screenshots: `%USERPROFILE%\Pictures\ADB Mirror\`
