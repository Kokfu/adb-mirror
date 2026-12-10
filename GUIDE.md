# MirrorPilot: User & Agent Guide

**MirrorPilot** (formerly **ADB Mirror**) is a small native Windows app and command-line tool built on `scrcpy` and `adb`. It mirrors and controls one or many Android phones at once, repeats your actions on several phones together (**Group Control**), runs no-code **Automations**, and gives AI apps a supervised MCP server. The GUI and the CLI share the same phones, sessions and settings.

> **Coming from ADB Mirror?** Nothing to migrate: MirrorPilot reads the same data folder (`%LOCALAPPDATA%\adb-mirror`). The old `adb-mirror` and `adb-mirror-gui` commands still work and behave exactly as before; new setups should use `mirrorpilot`.

---

## 1. Quick Start (No Commands Needed)

1. Open **MirrorPilot** from the Start menu or the Desktop shortcut.
2. On a new install, the **setup guide** walks you through four steps: get the phone tools (one click installs `scrcpy` and `adb` via WinGet), turn on **USB debugging** (with tips per brand), connect, and see your screen. Reopen it any time from **Settings › Show the setup guide**.
3. Phones appear on the **Devices** page on their own (refreshed every 2 seconds).
4. Click **`Mirror`** on a phone, or **`Mirror all`** at the top to open every ready phone at once.

> **Tip:** in **Settings › Mirroring**, turn on **Mirror every phone when MirrorPilot starts** to open all phones automatically.

---

## 2. The Window

The left rail has five pages: **Devices**, **Group Control**, **Automations**, **AI Agents** and **Settings**. Below it, the agent card shows whether AI apps may control your phones, with a **`Take over`** button that pauses them at once.

### Devices
| Control | What it does |
| :--- | :--- |
| **`Mirror all`** / **`Stop all`** | Open a mirror window for every ready phone, or close every mirror window (closing cleanly, so recordings are finished). |
| **`Add device`** | Connect over Wi-Fi: switch a plugged-in phone to Wi-Fi, type an address, reconnect to a phone you used before, or pair an Android 11+ phone with a code. |
| **Phone card** | Name (click to rename; empty resets to the model), battery, connection, and **`Mirror`** / **`Stop`**. **`Use over Wi-Fi`** on a USB phone switches it to wireless so you can unplug it. |
| **Note / PIN** | A private note or unlock PIN per phone, hidden by default and encrypted for your Windows account (DPAPI). **`Unlock`** uses it. |
| **Selection bar** | With phones selected: **`Control together`**, **`Unlock`**, **`Install APK…`** and **`Tile windows`** (arrange mirror windows side by side). |
| **Drag & drop** | Drop an `.apk` on the window to install it on the selected phones, or another file to copy it to `/sdcard/Download/`. |

---

## 3. Group Control: the Same Action on Several Phones

1. Mirror two or more phones.
2. Open **Group Control** and include the phones you want under **Phones in the group** (only mirrored phones follow along).
3. Click **`Start controlling together`**. Now use **any** of their mirror windows; the others repeat it:
   - **Click** → tap at the same relative spot (works across different screen sizes and orientations)
   - **Click & hold** → long press · **Drag** → swipe · **Wheel** → scroll
   - **Right-click** → Back · **Middle-click** → Home
   - **Typing** → text and keys (`Enter`, `Backspace`, `Tab`, `Space`, arrows, `Esc`)
4. **Quick keys** (`Unlock`, `Wake`, `Home`, `Back`, `Recent apps`), **Tap a button by its text** and **Scroll and turn pages** act on every included phone, mirrored or not.
5. Click **`Stop controlling together`** to control each phone on its own again.

---

## 4. Automations (No Coding)

Open **Automations** to build routines that run on several phones at once:

1. **Run on:** tick the phones to use (or **`All`** / **`None`**). The choice is saved per automation.
2. **Try a starter:** pick **Browse Website & Scroll**, **Open Google & Screenshot** or **Clean Return Home** in the **Automation** list and click **`Run on N phones`**.
3. **Unlock first:** an **Unlock** step wakes each phone, swipes up and enters that phone's saved PIN (skipped if it's already unlocked).
4. **Record:** click **`Record`**, then tap, swipe, scroll, right-click (Back), middle-click (Home) or type in any mirror window. Steps appear as you go; click **`Stop recording`** when done.
5. **Add steps by hand** under **Add a step**:
   - **Website**: opens a link in Chrome (skips browser and dual-app choosers).
   - **App or game**: opens an app by package name. Easiest: open the app on the phone and click **`Use Open App`** on the step, or **`Load apps from phone`** to pick from a list.
   - **Tap text** / **Tap if shown** / **Wait for text**: find buttons by their visible label, so they work on any screen size. *Tap if shown* skips quietly when the text isn't there (handy for pop-ups).
   - **Scroll**, **Type**, **Key**, **Wait**, **Screenshot**. Reorder with **↑ ↓**, remove with **✕**.
6. **Repeat** (1×–20×) and **Run every** (5–60 min) run it again automatically; **Export** / **Import** share it as JSON.
7. Automations are saved in `%LOCALAPPDATA%\adb-mirror\automations.json`, so scripts and AI apps can run them too: `mirrorpilot run "Routine Name" --json`.

---

## 5. Why Lockscreen Passwords Show a Black Screen (and How to Handle It)

- **Why the screen turns black**: Android sets the OS-level **`FLAG_SECURE`** flag on lockscreen PIN/password screens (and banking/DRM apps). Android's compositor intentionally blocks `scrcpy` and `adb screencap` from capturing `FLAG_SECURE` windows so screen-capture software cannot read passwords. This is enforced by Android itself (and cannot be bypassed without root).
- **Why typing your PIN may be blocked on some phones (especially Huawei EMUI / Xiaomi MIUI / Oppo)**:
  1. Many OEMs block injected software keyboard/touch events on secure screens unless you enable extra Developer Options such as **"USB debugging (Security settings)"** or **"Allow ADB debugging in charge-only mode"**.
  2. **Built-in workaround (keyboard mode)**: in **Settings › Mirroring**, turn on **Type with your PC keyboard** (`--keyboard=uhid`), then click **`Apply to open windows`**. Click the phone window, press **Space** / **Enter** to open the PIN/password prompt, and type your PIN/password + **Enter** on your PC keyboard even while the screen is black.
  3. **Xiaomi HyperOS (Android 14) disconnect on unlock**: HyperOS momentarily resets its ADB/display bridge the instant you unlock a secure lockscreen, causing `scrcpy` to drop (`WARN: Device disconnected`). **Reconnect automatically** (on by default in **Settings › Mirroring**) automatically detects this and re-opens the unlocked mirror after a short 1.2s settle delay — while still leaving windows closed if you click **X** or **Stop** manually.
  4. **Best setup for test phones**: Keep **Keep the phone awake** on (the default in **Settings › Mirroring**), or set Screen Lock to **Swipe / None** on dedicated test devices so they don't re-lock during sessions.

---

## 6. How to Get the Best Wi-Fi Performance & Reliability

1. **Smoother over Wi-Fi (on by default)**: in **Settings › Mirroring** it caps Wi-Fi streams to `1024px`, `4 Mbps`, and disables audio over Wi-Fi — cutting Wi-Fi bandwidth by ~60% so even 3+ wireless phones stay smooth with low latency.
2. **Reconnect quickly**: every Wi-Fi address you connect to is listed under **Add device › Connected before**; click it to reconnect without retyping.
3. **USB → Wi-Fi in one click**: plug in once, click **`Use over Wi-Fi`** on the phone card, wait for the confirmation, and unplug.
4. **Android 11+ wireless pairing (no cable)**: in **Add device**, open the pairing tab, enter the `IP:port` and 6-digit code from **Developer options → Wireless debugging → Pair device with pairing code**, click **`Pair`**, then connect to the main Wireless debugging `IP:port`.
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

## 8. Using `mirrorpilot` with AI Agents, MCP & Scripts

**Any AI app that supports MCP or shell commands** (Claude Desktop, Claude Code, Cursor, Antigravity, Codex, Windsurf, Gemini CLI, or PowerShell/Python scripts) can work with your phones. `mirrorpilot` is on your user `PATH`, shares live sessions with the GUI, supports **`--json`** on every command, includes a **20-tool MCP server (`mirrorpilot mcp`)** with optional `inline_image: true` screenshots, and never blocks the caller's pipes when it starts mirrors.

### Supervising agents (AI Agents page)
- **Paused by default** on a new install: agents can look (list phones, screenshots, screen contents, logs) but every other tool returns `PAUSED_BY_HUMAN` until you click **`Let agents continue`**. **`Take over`** pauses them again at any time. If the pause setting can't be read, agents are treated as paused.
- **What agents may do**: switches for **Control phones** and **Install apps & run automations**, and **Which phones** to limit them to specific devices. Blocked calls return `NOT_PERMITTED` or `PHONE_NOT_ALLOWED`.
- **Recent activity** lists each call with its phone and result; typed text is recorded only as a length.
- **Connect an AI app** shows a ready config for Claude Desktop, Claude Code, Cursor, Codex and Antigravity with the full program path, and **`Test connection`** runs a real handshake.

### CLI Command Reference

```powershell
# Diagnostics & device discovery
mirrorpilot doctor --json
mirrorpilot list --json
mirrorpilot status --json

# Mirror ALL online devices concurrently (non-blocking, pipe-safe)
mirrorpilot start --all --json

# Mirror with options or hardware-encoded MP4 screen recording
mirrorpilot start K7ENW19708002130 --always-on-top --keyboard-uhid --max-size 1280 --max-fps 60 --json
mirrorpilot start --all --record demo.mp4 --json

# Gracefully stop one device or all active mirrors (finalizes recordings cleanly)
mirrorpilot stop K7ENW19708002130 --json
mirrorpilot stop --all --json

# Rename a device, save an encrypted local note/PIN, or tile windows
mirrorpilot rename K7ENW19708002130 "Huawei Test 1" --json
mirrorpilot note K7ENW19708002130 "PIN: 123456" --json
mirrorpilot tile --json

# Wireless ADB helpers
mirrorpilot wireless K7ENW19708002130 --port 5555 --json
mirrorpilot pair 192.168.1.50:37123 123456 --json
mirrorpilot connect 192.168.1.50:5555 --json
mirrorpilot disconnect 192.168.1.50:5555 --json

# Screenshots, UI tree inspection, foreground app & logcat
mirrorpilot screenshot K7ENW19708002130 --out screen.png --json
mirrorpilot open-shots --json
mirrorpilot ui-tree K7ENW19708002130 --json
mirrorpilot current-app --json
mirrorpilot logcat K7ENW19708002130 -n 80 --json

# Batch app & file operations across all online (or --serial) devices
mirrorpilot install-apk app.apk --json
mirrorpilot push-file test.pdf --remote /sdcard/Download/ --json
mirrorpilot stop-app com.example.app --json
mirrorpilot clear-app com.example.app --json

# Broadcast synchronized input concurrently across all online (or selected) devices
mirrorpilot broadcast unlock --json
mirrorpilot broadcast tap 0.5 0.5 --json
mirrorpilot broadcast swipe 0.5 0.8 0.5 0.2 --ms 260 --json
mirrorpilot broadcast scroll left --json
mirrorpilot broadcast open-url "https://example.com" --package chrome --json
mirrorpilot broadcast launch com.android.chrome --json
mirrorpilot broadcast wait-text "Rust" --timeout 15 --json
mirrorpilot broadcast click-text "Settings" --json
mirrorpilot broadcast key HOME --json
mirrorpilot broadcast text "hello world" --json
mirrorpilot broadcast tap 0.5 0.5 --serial SERIAL1 --serial SERIAL2 --json

# Saved no-code automations, Human Takeover lock, MCP server & GUI
mirrorpilot automations --json
mirrorpilot run "Browse Website & Scroll" --json
mirrorpilot agent-pause on --json
mirrorpilot agent-pause off --json
mirrorpilot mcp
mirrorpilot gui
```

### Giving Other AI Agents Instructions (e.g., `CLAUDE.md` / `.cursorrules`)
If you have an Antigravity skill for ADB Mirror (in `%USERPROFILE%\.agents\skills\`), it keeps working through the `adb-mirror` command. For other agents, you can paste:
> *Use `mirrorpilot` (on PATH) with `--json` to manage connected Android devices: `mirrorpilot status --json`, `mirrorpilot start --all --json`, `mirrorpilot stop --all --json`, `mirrorpilot screenshot <serial> --out screen.png --json`, and `mirrorpilot broadcast tap|swipe|key|text ... --json`.*

---

## 9. Building & Re-installing After Code Changes

```powershell
cargo build --release
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

### File Locations
| What | Location |
| :--- | :--- |
| Programs (`mirrorpilot*.exe`, `adb-mirror*.exe` launchers, `uninstall.ps1`) | `%LOCALAPPDATA%\Programs\MirrorPilot\` |
| Options, device names, Wi-Fi addresses, encrypted notes/PINs | `%LOCALAPPDATA%\adb-mirror\config.json` |
| Automations | `%LOCALAPPDATA%\adb-mirror\automations.json` |
| Agent pause, permissions and activity log | `%LOCALAPPDATA%\adb-mirror\agent_pause.json`, `agent_permissions.json`, `agent_activity.jsonl` |
| Live mirror sessions | `%LOCALAPPDATA%\adb-mirror\sessions.json` |
| Per-phone `scrcpy` logs | `%LOCALAPPDATA%\adb-mirror\logs\<serial>.log` |
| Window size and theme | `%APPDATA%\ADB Mirror\` |
| Screenshots | `%USERPROFILE%\Pictures\ADB Mirror\` |

To uninstall, use **Settings › Apps › MirrorPilot**, or run `uninstall.ps1` in the program folder. It keeps your data unless you type `YES` (or pass `-RemoveData`).
