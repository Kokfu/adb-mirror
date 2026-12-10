# ADB Mirror — User & Agent Guide

**ADB Mirror** is a lightweight, native Rust desktop app and CLI wrapper for `scrcpy` + `adb`. It lets you mirror and control one or many Android devices concurrently with one click, synchronize mouse/keyboard actions across multiple mirrored screens (**Sync Control**), and exposes a structured JSON CLI so AI agents can control the exact same sessions.

---

## 1. Quick Start (No Commands Needed)

1. Plug in your Android phone(s) via USB (with **USB Debugging** enabled in Developer Options).
2. Double-click **`ADB Mirror`** on your **Desktop** (or search **ADB Mirror** in the Windows Start Menu).
3. Connected devices appear automatically (auto-refreshes every 2 seconds).
4. Click **`Mirror`** on one device — or **`Mirror All`** to open all connected devices side-by-side at once.

> **Tip — Instant 1-Click Auto-Mirror:**  
> Click **`Options ▼`** → check **`Auto-mirror on launch`**. Next time you double-click the Desktop shortcut, every online device starts mirroring immediately.

---

## 2. GUI Controls Explained

### Header Bar
| Control | What it does |
| :--- | :--- |
| **`Mirror All`** | Starts concurrent `scrcpy` windows for every online device not already mirrored, staggered with non-overlapping `--port` ranges so windows don't collide. |
| **`Stop All`** | Gracefully closes (`WM_CLOSE`) all active `scrcpy` mirror windows started by `adb-mirror`, finalizing any active recordings cleanly. |
| **`Refresh`** | Forces an immediate `adb devices -l` refresh (also runs automatically every 2s). |
| **`Shots`** | Opens your saved screenshots directory (`%USERPROFILE%\Pictures\ADB Mirror\`) directly in File Explorer. |
| **`Tile`** | *(Shown when 2+ devices are mirrored)* Snaps all active `scrcpy` windows neatly side-by-side inside your monitor work area, wrapping into rows automatically when needed. |
| **`Pause Agents`** | **Human Takeover toggle** — pauses all mutating MCP AI agent actions (`PAUSED_BY_HUMAN`) while keeping read/inspect tools working so AI agents never fight your mouse. |
| **`?`** | Toggles an inline `scrcpy` keyboard & mouse shortcuts cheatsheet. |
| **`Options ▼`** | Expands saved mirror settings (persisted automatically to `%LOCALAPPDATA%\adb-mirror\config.json`). |

### Device Card Controls
| Control | What it does |
| :--- | :--- |
| **Checkbox (left)** | Includes/excludes this device in **Sync Control** and the quick broadcast buttons (`Back`, `Home`, `Recents`, `Wake`). All devices are checked by default. |
| **`Rename`** | Edit a custom nickname for the phone (e.g. `Test Phone 1`). Press **Enter** to save (empty name resets to the device model). Used on the card, in `scrcpy` window titles, and in CLI JSON output. |
| **`Note` (`+ Add note / PIN`)** | Store a private local note (e.g. lockscreen PIN/password or test account label) beside each device. Masked (`******`) by default with 1-click **`Show`/`Hide`**, **`Copy`**, and **`Edit`**. Encrypted at rest using Windows **DPAPI (`CryptProtectData`)** in `%LOCALAPPDATA%\adb-mirror\config.json`. |
| **Battery badge** | Live battery percentage and charging (`+`) indicator refreshed every 15 seconds. |
| **Drag & Drop APK/File** | Drag any `.apk` onto the ADB Mirror window to batch-install concurrently on all checked phones, or drop any other file to push it to `/sdcard/Download/`. |
| **`Mirror` / `Stop`** | Starts or stops mirroring for that device. Active mirrors display a green **`MIRRORING`** badge and PID. |
| **`Shot`** | Captures an instant PNG screenshot to `%USERPROFILE%\Pictures\ADB Mirror\`. Click **`Shots Folder`** in the header to view them. |
| **`Wi-Fi`** | *(USB devices)* Enables `adb tcpip 5555`, detects the phone's Wi-Fi IP, connects wirelessly, and copies your custom nickname to the Wi-Fi entry so you can unplug USB. |
| **`Drop`** | *(Wi-Fi devices)* Disconnects that wireless ADB device. |

---

## 3. Sync Control — Apply the Same Action Across Multiple Devices Simultaneously

When mirroring 2, 3, or more phones concurrently, you can control all of them at once:

1. Mirror your devices (click **`Mirror All`** or **`Mirror`** on each).
2. Make sure the **checkbox** on each device you want to control together is ticked (checked by default).
3. Click **`Sync Control: OFF`** in the Sync Bar so it turns purple (**`Sync Control: ON`**).
4. Now interact with **ANY** of the synced `scrcpy` windows — every action replicates in real time to all other synced devices:
   - **Left-click** → Tap at the same relative position (works for both same-size and different-resolution screens, portrait or landscape)
   - **Click & hold** → Long press
   - **Click & drag** → Swipe / scroll
   - **Right-click** → Back (`KEYCODE_BACK`)
   - **Middle-click** → Home (`KEYCODE_HOME`)
   - **Mouse wheel** → Vertical scroll up/down
   - **Keyboard typing** → Types text and navigation keys (`Enter`, `Backspace`, `Tab`, `Space`, arrow keys, `Esc`)
5. Use the quick broadcast buttons on the right of the Sync Bar (**`Back`**, **`Home`**, **`Recents`**, **`Wake`**) for instant 1-click actions across all checked devices.
6. Click **`Sync Control: ON`** again to turn it **OFF** and control each phone independently.

---

## 4. No-Code Automations & Live Macro Recorder (Zero Coding Required)

Open the **`Automations`** tab at the top of **ADB Mirror** to create and run multi-device routines completely visually — no Command Prompt or programming needed:

1. **Pick Which Phones to Run On (`Run On:`)**: Right below the routine header, tick or untick individual phones (or click **`All`** / **`None`**). Your selection is saved separately for each routine!
2. **Try a Starter Template**: Pick **`Browse Website & Scroll`**, **`Open Google & Screenshot`**, or **`Clean Return Home`** from the **Routine** dropdown and click **`Run`**.
3. **Auto-Wake & Unlock (`+ Unlock`)**: Add **`+ Unlock`** as Step 1 of any routine (already included in starter templates). It checks if each phone is asleep/locked (skips safely if already unlocked), wakes the display, swipes up, and automatically enters each phone's own saved **Note/PIN** (from the `Devices` tab) if it has a lockscreen PIN!
4. **Record Your Actions Live (`Record`)**:
   - Click **`+ New`** (or pick any routine), then click **`Record`**.
   - Click, swipe, scroll, right-click (Back), middle-click (Home), or type inside **any mirrored phone window**.
   - Every action automatically appears as a clean visual block (with pauses and grouped text!).
   - Click **`Stop Rec`**, choose **`Repeat` (`1x`–`20x`)**, and click **`Run`** to replay across all checked devices concurrently.
3. **Add Visual Blocks Manually (`+ Add Step`)**:
   - **`+ Website`** — Open any URL directly in Chrome (bypasses browser/Dual-Apps choosers).
   - **`+ App/Game`** — Launch any installed app/game by package name. **Easiest way (no guessing!):** open the app or game on your phone, then click **`Use Open App`** right on the step card to auto-fill its exact package ID — or click **`Load Apps`** to pick from your installed packages!
   - **`+ Tap Text`** / **`+ Wait Text`** — Size-independent! Finds and taps buttons/links by visible label on each phone's own layout.
   - **`+ Scroll`**, **`+ Type`**, **`+ Button`**, **`+ Wait`**, **`+ Shot`** — Reorder with **`^`/`v`**, delete with **`x`**, and stop anytime with **`Stop`**.
4. **Shared with CLI & AI Agents**: Every routine saves to `%LOCALAPPDATA%\adb-mirror\automations.json`, so you or an AI agent can also run it via `adb-mirror run "Routine Name" --json`.

---

## 5. Why Lockscreen Passwords Show a Black Screen (and How to Handle It)

- **Why the screen turns black**: Android sets the OS-level **`FLAG_SECURE`** flag on lockscreen PIN/password screens (and banking/DRM apps). Android's compositor intentionally blocks `scrcpy` and `adb screencap` from capturing `FLAG_SECURE` windows so screen-capture software cannot read passwords. This is enforced by Android itself (and cannot be bypassed without root).
- **Why typing your PIN may be blocked on some phones (especially Huawei EMUI / Xiaomi MIUI / Oppo)**:
  1. Many OEMs block injected software keyboard/touch events on secure screens unless you enable extra Developer Options such as **"USB debugging (Security settings)"** or **"Allow ADB debugging in charge-only mode"**.
  2. **Built-in workaround — HID Keyboard Mode**: Open **`Options ▼`** and enable **`HID keyboard`** (`--keyboard=uhid`), then click **`Apply & Restart Mirrors`**. Click the phone window, press **Space** / **Enter** to open the PIN/password prompt, and type your PIN/password + **Enter** on your PC keyboard even while the screen is black.
  3. **Xiaomi HyperOS (Android 14) disconnect on unlock**: HyperOS momentarily resets its ADB/display bridge the instant you unlock a secure lockscreen, causing `scrcpy` to drop (`WARN: Device disconnected`). **`Auto-reconnect on disconnect`** (enabled by default in **`Options ▼`**) automatically detects this and re-opens the unlocked mirror after a short 1.2s settle delay — while still leaving windows closed if you click **X** or **Stop** manually.
  4. **Best setup for test phones**: Keep **Stay awake** enabled (checked by default in `ADB Mirror`), or set Screen Lock to **Swipe / None** on dedicated test devices so they don't re-lock during sessions.

---

## 6. How to Get the Best Wi-Fi Performance & Reliability

1. **Built-in Wi-Fi Auto-Optimize (ON by default)**: In **`Options ▼`**, **`Wi-Fi optimize (1024px · 4M)`** automatically caps Wi-Fi streams to `1024px`, `4 Mbps`, and disables audio over Wi-Fi — cutting Wi-Fi bandwidth by ~60% so even 3+ wireless phones stay smooth with low latency.
2. **Saved Wi-Fi Quick Reconnect**: Every Wi-Fi host you connect to is saved in the **`Saved Wi-Fi:`** bar at the bottom of the app — click its pill anytime to reconnect without retyping the IP.
3. **1-Click USB → Wi-Fi**: Plug in once via USB, click **`Wi-Fi`** on the device card, wait for the green toast, and unplug.
4. **Android 11+ Wireless Pairing (No USB Cable Needed)**: Click **`Pair`** at the bottom right, enter the pairing `IP:port` and 6-digit code from **Developer Options → Wireless Debugging → Pair device with pairing code**, click **`Pair Now`**, then connect to the main Wireless Debugging `IP:port`.
5. **Network tips**:
   - Connect PC + phones to **5 GHz Wi-Fi** (avoid crowded 2.4 GHz).
   - For the lowest possible wireless latency (~15–25ms), turn on **Windows Mobile Hotspot (5 GHz)** on your PC and connect your test phones directly to it.

---

## 7. Useful `scrcpy` Shortcuts Inside Any Mirrored Window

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
| **`Ctrl + C` / `Ctrl + V`** | Copy / Paste between PC and Android |
| **Drag & drop `.apk`** | Installs the APK onto the phone |
| **Drag & drop any file** | Pushes the file to `/sdcard/Download/` |

---

## 8. Using `adb-mirror` with AI Agents, MCP & Scripts

**Any AI agent that supports MCP or shell commands** (Claude Desktop, Cursor, Antigravity, Codex, Windsurf, Gemini CLI, or PowerShell/Python scripts) can control connected physical phones immediately. `adb-mirror` is on your User `PATH`, shares live session state with the GUI, supports **`--json`** on every subcommand, exposes a built-in **20-tool MCP stdio server (`adb-mirror mcp`)** with optional native `inline_image: true` screenshots, and never hangs caller pipes when starting mirrors.

### CLI Command Reference

```powershell
# Diagnostics & device discovery
adb-mirror doctor --json
adb-mirror list --json
adb-mirror status --json

# Mirror ALL online devices concurrently (non-blocking, pipe-safe)
adb-mirror start --all --json

# Mirror with options or hardware-encoded MP4 screen recording
adb-mirror start K7ENW19708002130 --always-on-top --keyboard-uhid --max-size 1280 --max-fps 60 --json
adb-mirror start --all --record demo.mp4 --json

# Gracefully stop one device or all active mirrors (finalizes recordings cleanly)
adb-mirror stop K7ENW19708002130 --json
adb-mirror stop --all --json

# Rename a device, save an encrypted local note/PIN, or tile windows
adb-mirror rename K7ENW19708002130 "Huawei Test 1" --json
adb-mirror note K7ENW19708002130 "PIN: 123456" --json
adb-mirror tile --json

# Wireless ADB helpers
adb-mirror wireless K7ENW19708002130 --port 5555 --json
adb-mirror pair 192.168.1.50:37123 123456 --json
adb-mirror connect 192.168.1.50:5555 --json
adb-mirror disconnect 192.168.1.50:5555 --json

# Screenshots, UI tree inspection, foreground app & logcat
adb-mirror screenshot K7ENW19708002130 --out screen.png --json
adb-mirror open-shots --json
adb-mirror ui-tree K7ENW19708002130 --json
adb-mirror current-app --json
adb-mirror logcat K7ENW19708002130 -n 80 --json

# Batch app & file operations across all online (or --serial) devices
adb-mirror install-apk app.apk --json
adb-mirror push-file test.pdf --remote /sdcard/Download/ --json
adb-mirror stop-app com.example.app --json
adb-mirror clear-app com.example.app --json

# Broadcast synchronized input concurrently across all online (or selected) devices
adb-mirror broadcast unlock --json
adb-mirror broadcast tap 0.5 0.5 --json
adb-mirror broadcast swipe 0.5 0.8 0.5 0.2 --ms 260 --json
adb-mirror broadcast scroll left --json
adb-mirror broadcast open-url "https://example.com" --package chrome --json
adb-mirror broadcast launch com.android.chrome --json
adb-mirror broadcast wait-text "Rust" --timeout 15 --json
adb-mirror broadcast click-text "Settings" --json
adb-mirror broadcast key HOME --json
adb-mirror broadcast text "hello world" --json
adb-mirror broadcast tap 0.5 0.5 --serial SERIAL1 --serial SERIAL2 --json

# Saved no-code automations, Human Takeover lock, MCP server & GUI
adb-mirror automations --json
adb-mirror run "Browse Website & Scroll" --json
adb-mirror agent-pause on --json
adb-mirror agent-pause off --json
adb-mirror mcp
adb-mirror gui
```

### Giving Other AI Agents Instructions (e.g., `CLAUDE.md` / `.cursorrules`)
Antigravity automatically discovers the installed global skill at `C:\Users\kokfu\.agents\skills\adb-mirror\SKILL.md`. For other agents, you can paste:
> *Use `adb-mirror` (on PATH) with `--json` to manage connected Android devices: `adb-mirror status --json`, `adb-mirror start --all --json`, `adb-mirror stop --all --json`, `adb-mirror screenshot <serial> --out screen.png --json`, and `adb-mirror broadcast tap|swipe|key|text ... --json`.*

---

## 9. Building & Re-installing After Code Changes

```powershell
cargo build --release
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

### File Locations
| What | Location |
| :--- | :--- |
| Installed binaries & icon | `%LOCALAPPDATA%\adb-mirror\` |
| Saved options, aliases & Wi-Fi hosts | `%LOCALAPPDATA%\adb-mirror\config.json` |
| Live mirror session tracker | `%LOCALAPPDATA%\adb-mirror\sessions.json` |
| Per-device `scrcpy` logs | `%LOCALAPPDATA%\adb-mirror\logs\<serial>.log` |
| Default screenshots | `%USERPROFILE%\Pictures\ADB Mirror\` |
