# ADB Mirror — User & Agent Guide

**ADB Mirror** is a lightweight, native Rust desktop app and CLI wrapper for `scrcpy` + `adb`. It lets you mirror and control one or many Android devices concurrently with one click — and exposes a clean JSON CLI so AI agents can control the exact same sessions.

---

## 1. Quick Start (No Commands Needed)

1. Plug in your Android phone via USB (with **USB Debugging** enabled in Developer Options).
2. Double-click **`ADB Mirror`** on your **Desktop** (or search **ADB Mirror** in the Windows Start Menu).
3. Your device appears automatically (the list refreshes every 2 seconds).
4. Click **`Mirror`** on a single device — or **`Mirror All`** to open all connected devices side-by-side at once.

> **Tip — Instant 1-Click Auto-Mirror:**  
> Click **`Options ▼`** in the top right and check **`Auto-mirror on launch`**. Next time you double-click the Desktop shortcut, every online device starts mirroring immediately with zero extra clicks.

---

## 2. GUI Controls Explained

### Header Bar
| Control | What it does |
| :--- | :--- |
| **`Mirror All`** | Starts concurrent `scrcpy` windows for every online device not already mirrored, automatically staggered so windows don't overlap. |
| **`Stop All`** | Cleanly closes all active `scrcpy` mirror windows started by `adb-mirror`. |
| **`Refresh`** | Forces an immediate `adb devices -l` refresh (also runs automatically every 2s). |
| **`Options ▼`** | Expands saved mirror settings (persisted automatically to `%LOCALAPPDATA%\adb-mirror\config.json`). |

### Device Card Buttons
| Button | Availability | What it does |
| :--- | :--- | :--- |
| **`Mirror` / `Stop`** | Online devices | Starts or stops mirroring for that specific device. Active devices show a green **`MIRRORING`** badge and PID. |
| **`Shot`** | Online devices | Captures an instant PNG screenshot to `%USERPROFILE%\Pictures\ADB Mirror\`. |
| **`Wi-Fi`** | USB devices | Enables `adb tcpip 5555`, detects the phone's Wi-Fi IP, and connects wirelessly so you can unplug the USB cable. |
| **`Drop`** | Wi-Fi devices | Disconnects that wireless ADB device (`adb disconnect`). |

### Mirror Options (`Options ▼`)
- **Stay awake** — Keeps USB-connected devices awake while mirroring.
- **Always on top** — Keeps mirrored phone windows floating above other apps.
- **Turn screen off** — Turns off the phone's physical screen while mirroring to save battery/OLED wear.
- **Mute audio** — Disables audio forwarding (`--no-audio`). *(Note: `scrcpy` audio forwarding requires Android 11+; Android 10 and older automatically mirror video-only.)*
- **Borderless** — Hides the Windows title bar on mirrored phone windows.
- **Auto-mirror on launch** — Automatically mirrors all online devices when you open `ADB Mirror`.
- **Max size** — Caps the longest video edge (`Native`, `1280px`, `1024px`, `800px`) for even lower latency over Wi-Fi.
- **FPS** — Caps frame rate (`Default`, `60 fps`, `30 fps`).

---

## 3. Running Multiple Devices Concurrently

- Connect as many USB devices, Wi-Fi devices, and Android emulators as you want.
- Click **`Mirror All`** (or click **`Mirror`** on each device card individually).
- Each device launches in its own independent `scrcpy` window titled **`<Model> [<serial>]`** at a staggered screen offset so you can see and interact with them simultaneously.
- Closing the **ADB Mirror** control window does **not** close your active mirrored phone windows. Reopening **ADB Mirror** later automatically detects and tracks those running `scrcpy` sessions.

---

## 4. Useful `scrcpy` Shortcuts Inside Any Mirrored Window

Once a phone screen window is open, you can control it with mouse & keyboard:

| Shortcut | Action |
| :--- | :--- |
| **Left-click / Drag** | Tap / Swipe |
| **Right-click** | Back button |
| **Middle-click** | Home button |
| **`Alt + F`** | Toggle fullscreen |
| **`Alt + O`** | Turn physical phone screen OFF (keeps mirroring) |
| **`Alt + Shift + O`** | Turn physical phone screen ON |
| **`Alt + P`** | Power button |
| **`Alt + S`** | App switcher (Recents) |
| **`Alt + N`** | Expand notification panel |
| **`Alt + Up / Down`** | Volume Up / Down |
| **`Ctrl + C` / `Ctrl + V`** | Copy / Paste between PC and Android |
| **Drag & drop `.apk`** | Installs the APK onto the phone |
| **Drag & drop any file** | Pushes the file to `/sdcard/Download/` |

---

## 5. Wireless Mirroring (No USB Cable)

### Method A: 1-Click USB-to-Wi-Fi (Easiest)
1. Connect your PC and Android phone to the **same Wi-Fi network**.
2. Plug the phone in via USB once.
3. Click **`Wi-Fi`** on the device card.
4. Wait ~1 second for the green toast (`Wireless ADB ready at 192.168.x.x:5555`).
5. Unplug the USB cable and click **`Mirror`** on the new `Wi-Fi` device card.

### Method B: Manual IP Connect
1. In the bottom **`Wi-Fi ADB:`** bar, type `192.168.1.50:5555` (or just `192.168.1.50` — port `5555` is added automatically).
2. Press **Enter** or click **`Connect`**.

---

## 6. Using `adb-mirror` with AI Agents & Scripts

`adb-mirror.exe` is installed on your `PATH` and shares the exact same live session state (`%LOCALAPPDATA%\adb-mirror\sessions.json`) with the GUI. Every command supports **`--json`** for structured machine-readable output, and **`start`** runs detached so it never blocks an agent.

### Command Reference

```powershell
# 1. Discover connected devices (serial, model, transport, android_version, mirroring, mirror_pid)
adb-mirror list --json

# 2. Full system & session status (includes adb/scrcpy paths and active sessions)
adb-mirror status --json

# 3. Start mirroring ALL online devices concurrently (non-blocking)
adb-mirror start --all --json

# 4. Start mirroring specific device(s) with options
adb-mirror start K7ENW19708002130 --always-on-top --max-size 1280 --max-fps 60 --json

# 5. Force-restart mirroring on a device
adb-mirror start K7ENW19708002130 --force --json

# 6. Stop one device or stop all active mirror sessions
adb-mirror stop K7ENW19708002130 --json
adb-mirror stop --all --json

# 7. Switch a USB phone to Wi-Fi ADB or connect/disconnect manually
adb-mirror wireless K7ENW19708002130 --port 5555 --json
adb-mirror connect 192.168.1.50:5555 --json
adb-mirror disconnect 192.168.1.50:5555 --json

# 8. Capture a fast PNG screenshot (serial optional if only 1 device is online)
adb-mirror screenshot --out screen.png --json
adb-mirror screenshot K7ENW19708002130 --out screen.png --json

# 9. Open the GUI window
adb-mirror gui
```

### Example JSON Output (`adb-mirror status --json`)

```json
{
  "ok": true,
  "status": {
    "adb_path": "...\\platform-tools\\adb.exe",
    "scrcpy_path": "...\\scrcpy-win64-v4.1\\scrcpy.exe",
    "devices": [
      {
        "serial": "K7ENW19708002130",
        "state": "device",
        "online": true,
        "model": "STK L22",
        "transport": "usb",
        "android_version": "10",
        "mirroring": true,
        "mirror_pid": 16548
      }
    ],
    "sessions": [
      {
        "serial": "K7ENW19708002130",
        "model": "STK L22",
        "pid": 16548,
        "window_title": "STK L22 [K7ENW19708002130]",
        "log_path": "C:\\Users\\kokfu\\AppData\\Local\\adb-mirror\\logs\\K7ENW19708002130.log"
      }
    ]
  }
}
```

### Prompting an AI Agent to Use It
You can tell any agent (Antigravity, Claude Code, Codex, etc.):
> *"Use `adb-mirror status --json` to check connected Android devices, `adb-mirror start --all --json` to mirror them, and `adb-mirror screenshot <serial> --out screen.png --json` to inspect the screen."*

---

## 7. Building & Re-installing After Code Changes

Prerequisites:
- [Rust (`rustup`)](https://rustup.rs/) with `stable-x86_64-pc-windows-gnu` (or MSVC)
- `adb` (Android Platform Tools) and `scrcpy` (`winget install Genymobile.scrcpy Google.PlatformTools`)

```powershell
# Compile optimized release binaries
cargo build --release

# Install binaries to %LOCALAPPDATA%\adb-mirror, update Desktop/Start Menu shortcuts & User PATH
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

---

## 8. File Locations & Troubleshooting

| What | Location |
| :--- | :--- |
| Installed binaries & icon | `%LOCALAPPDATA%\adb-mirror\` |
| Saved options | `%LOCALAPPDATA%\adb-mirror\config.json` |
| Active session tracker | `%LOCALAPPDATA%\adb-mirror\sessions.json` |
| Per-device `scrcpy` logs | `%LOCALAPPDATA%\adb-mirror\logs\<serial>.log` |
| Default screenshots | `%USERPROFILE%\Pictures\ADB Mirror\` |

### Common Issues
- **Device shows `UNAUTHORIZED`**: Unlock your phone and tap **Allow USB debugging** (check *Always allow from this computer*).
- **Device doesn't appear**: Confirm **Developer Options → USB Debugging** is enabled, try another USB data cable (some cables are charge-only), or run `adb kill-server; adb start-server`.
- **Mirror closes immediately**: Open `%LOCALAPPDATA%\adb-mirror\logs\<serial>.log` to see the exact `scrcpy` output.
- **`adb-mirror` not recognized in terminal**: Close and reopen your terminal window so Windows reloads your updated User `PATH`.
