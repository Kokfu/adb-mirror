# DroidPilot — Master Plan

> **Historical document.** This is the planning log from the December 2026 redesign. "DroidPilot" was the working name. The product shipped as **MirrorPilot** in v0.8.0. For current usage, see the [README](../../README.md) and the [guide](../../GUIDE.md).

> Living progress document for the rebrand of **ADB Mirror → DroidPilot** (working name, see [Decision D0](#d0--product-name-blocking)).
> Branch: `feature/droidpilot-rebrand` · Base: `main @ 1546000 (v0.7.0)` · Last updated: **2026-12-11**
>
> Status legend: ✅ done · 🟡 in progress · ⏸ waiting for owner approval · ⬜ not started

---

## 0. Where we are (TL;DR)

| Phase | Scope | Status |
| :-- | :-- | :-- |
| 0 | Repository audit, competitor research, name availability | ✅ |
| 1 | Product strategy, information architecture, UX plan | ✅ (this document) |
| 2 | Brand identity, design system, UI mockups | ✅ proposal → ⏸ **approval needed** |
| 3 | Rebrand implementation + compatibility migration | 🟡 foundation landed (`src/brand.rs`, not yet wired) → ⏸ name |
| 4 | UI/UX rebuild + onboarding | ⏸ visual direction |
| 5 | AI & Integrations experience + docs | ⏸ permission model (D4) |
| 6 | Testing, benchmarks, release prep | ⬜ (baseline captured) |

**D0 decided 2026-12-11: MirrorPilot.** Remaining decisions: D1 (visual direction), D2 (IA), D4 (agent permission model), D6 (install location). Everything else proceeds on the recommendations below.

Deliverables so far:
- `docs/design/mirrorpilot-concept.html` — brand sheet, IA map, and 3 key screens (Devices · First run · AI Agents), dark + light.
- `assets/brand/mirrorpilot-mark.svg` — app mark, validated at 16/20/24/32/48 px on dark and light.
- `src/brand.rs` — single source of truth for identity + tested, non-destructive data migration.

---

## 1. Current project assessment (Phase 0)

### 1.1 What exists (v0.7.0)

| Area | Implementation | Size |
| :-- | :-- | --: |
| Core library | `src/lib.rs` — adb/scrcpy discovery, device listing, mirror lifecycle (detached spawn, port ranges, `WM_CLOSE` stop), broadcast actions, UI-tree parsing, unlock, DPAPI notes, doctor, tiling | 2,917 lines |
| GUI | `src/bin/adb-mirror-gui.rs` — egui 0.31 / glow, one `MirrorApp` struct, worker thread + mpsc | 3,453 lines (single file) |
| CLI | `src/bin/adb-mirror.rs` — clap, ~35 subcommands, `--json` everywhere | 1,314 lines |
| MCP | `src/mcp.rs` — hand-rolled stdio JSON-RPC, 20 tools, `PAUSED_BY_HUMAN` guard | 703 lines |
| Sync Control | `src/sync.rs` — Win32 low-level hooks → normalized coords → `monkey --port` TCP fast path, adb fallback, macro recorder | 1,136 lines |
| Automations | `src/automation.rs` — JSON routines, step engine, scheduler hooks | 616 lines |
| Distribution | `install.ps1` (copy to `%LOCALAPPDATA%\adb-mirror`, procedural .ico, shortcuts, PATH), `winget/Kokfu.ADBMirror.yaml`, GitHub Actions (test → clippy → build → zip on tag) | — |
| Tests | 17 unit tests (lib), all passing; no GUI/integration tests | — |

**Technical strengths to protect:** native single-process GUI (~48 MB private RAM), pipe-safe detached spawning, fast monkey TCP input path, deny-by-default MCP mutation guard (`is_mutating_tool` is an allow-list of read tools — safe by construction), atomic state writes, DPAPI notes, single-instance lock.

### 1.2 UX audit — first-time user lens

| # | Finding | Evidence | Severity |
| :-- | :-- | :-- | :-- |
| U1 | **Home screen overload.** Devices view stacks: dependency banner, a two-row Sync bar (Sync toggle, Pause Agents, Unlock, Wake, Recents, Home, Back, Tap Text + Tap All, 4 scroll/page buttons), shortcut drawer, Options drawer, device list, and a footer with Wi-Fi input, Pair, saved hosts and the toast. A newcomer sees ~25 controls before seeing a phone. | `adb-mirror-gui.rs:990–1660` | High |
| U2 | **No onboarding.** Empty state is two lines (“Connect … with USB Debugging enabled”); nothing explains *how* to enable USB debugging, which differs per OEM (Xiaomi needs a second “Security settings” toggle). `unauthorized` is shown but not explained as “tap Allow on your phone”. | `:1837–1860`, `:1917` | High |
| U3 | **Safety control is mis-filed.** *Pause Agents* sits in the Sync bar among gesture buttons, only on the Devices tab, and there is no indication *whether* an agent is connected or acting. | `:1453–1493` | High |
| U4 | **Wi-Fi requires ADB knowledge.** User must type `IP:port`; pairing needs the pairing port + code with no guidance. The one-click “Wi-Fi” on a USB card is good but undiscoverable. | footer `:1167–1301` | Medium |
| U5 | **Jargon labels.** “Sync Control: ON (2 mirrored · 14 actions)”, “Tap Text”, “Pg →”, “Shots”, “Options ▼”. Developer vocabulary in a consumer surface. | various | Medium |
| U6 | **Feedback is a single footer toast**: long operations (APK install, pair, start-all) have no progress state; errors persist until replaced; success auto-hides after 6 s. | `:633`, `:975` | Medium |
| U7 | **Misleading copy:** “restart ADB Mirror once finished” after WinGet install, though the poller re-detects tools every 2 s. | `:1377` | Low |
| U8 | **No design system.** 124 hard-coded `Color32::from_rgb`, 10 distinct font sizes (10–18.5), dark-only, per-widget corner radii. Theming or a light mode is impossible without tokens. | grep counts | Medium (blocks D1) |
| U9 | **Identity:** window icon is a procedural 32×32 bitmap; the `.exe` has **no embedded icon resource** (Explorer/Start show a generic icon); `install.ps1` re-draws the icon in PowerShell. | `:3399`, `install.ps1:24` | Medium |
| U10 | **Default window 690×600** is too narrow for a device grid; min 560×420. | `:3442` | Low |
| U11 | **Accessibility:** eframe built with `default-features = false` → AccessKit (screen readers) off; no keyboard shortcuts for primary actions; status relies partly on color. | `Cargo.toml` | Medium |

### 1.3 Developer / maintainer lens

- **D-1 Monolithic GUI file** (3.4 k lines, one `update()` of ~1,450 lines) — slows every UI change. Split into `ui/{theme,widgets,devices,group,automations,agents,settings,onboarding}.rs`.
- **D-2 Install dir == data dir** (`%LOCALAPPDATA%\adb-mirror` holds both exes and `config.json`). Any uninstaller would risk deleting user data. There is no uninstaller today.
- **D-3 MCP configs rely on PATH**, which isn’t refreshed in already-running clients → most common “server failed to start” cause. Generate configs with the absolute exe path.
- **D-4 README mixes measured numbers and estimates** in the same table (e.g. competitor RAM ranges, “typical Electron GUI”). Must be split into *measured* vs *estimated / reported by vendor*.
- **D-5 CI** builds only on tag push for packaging; no artifact on PRs; no size-regression gate.

### 1.4 Competitive landscape (researched 2026-12-11)

| Product | Stack | UX pattern | Lesson for us |
| :-- | :-- | :-- | :-- |
| scrcpy (157 k★) | C / SDL3 | CLI + one window, no device list | The engine; we are the cockpit around it. Don’t re-implement its shortcuts — surface them. |
| QtScrcpy (33 k★) | C++ / Qt | Button panel + separate windows, group control, game keymaps | Group control is valued; its panel UX is dense and dated. |
| Escrcpy (12.6 k★) | Electron + Vue | Single window, sidebar, embedded mirror, MCP “Copilot”, LAN auto-discovery | Closest feature rival — but Electron weight; some features in a paid fork. |
| RustDesk (134 k★) | Rust + Flutter | Connection-manager home, “works out of the box” | Polish bar: zero-config first run, one obvious primary action. |
| Vysor | Proprietary | Freemium; Wi-Fi/HD behind paywall | Our free Wi-Fi + recording is a clear differentiator. |
| mobile-mcp (11 k★) | Node | MCP-first; **auto-configures detected MCP clients** | Copy this idea natively: one click writes the client config. |
| Mobilerun / Droidrun (10 k★) | Python | CLI/TUI + cloud; `setup` + `ping` | Explicit “test connection” step builds confidence. |

**Positioning gap (inference):** nobody pairs a *native, lightweight* multi-device cockpit with a *built-in, human-supervised* MCP server and no-code automations. That is DroidPilot’s identity — not “another scrcpy GUI”.

### 1.5 Baseline measurements (before any change)

Measured 2026-12-11 on the owner’s Windows 11 Pro (10.0.26300) machine, `main @ 1546000`, release profile, 3 Wi-Fi phones attached (OPPO A76 / Android 13, Huawei nova 2i / Android 10, Xiaomi 11T / Android 14), adb 1.0.41, scrcpy 4.1.

| Metric | Value | Method |
| :-- | --: | :-- |
| GUI binary | **4,771,840 B** (4.55 MiB) | `target/release/adb-mirror-gui.exe` |
| CLI binary | **1,476,096 B** (1.41 MiB) | `target/release/adb-mirror.exe` |
| GUI private memory, idle, running session | **48.4 MB** (WS 37.3 MB, 7 threads, 283 handles) | `Get-Process` on the owner’s already-running GUI |
| CLI cold start `--version` | **min 10.4 / median 13.0 / max 38.1 ms** (n=15) | `Measure-Command` |
| CLI `status --json`, 3 Wi-Fi devices | 513–801 ms (n=5) | dominated by adb round-trips |
| Unit tests | 17 passed / 0 failed | `cargo test --release` |
| Clippy `-D warnings` | clean | `cargo clippy --all-targets` |
| GUI cold-start time | **not yet measured** — needs the running instance closed (single-instance lock) | ⬜ |

**Performance budget for the redesign (acceptance gates):** GUI binary ≤ +10 % (≤ 5.25 MB); idle private RAM ≤ +10 % (≤ 53 MB); CLI cold start median ≤ 20 ms; no change to Sync Control input path latency (same `sync.rs` hot path; re-measure with `monkey` benchmark).

---

## 2. Name availability (Phase 0) — ⚠ material finding

Checked 2026-12-11 (registry APIs queried directly; trademark check is web-search only, **not legal advice**):

| Check | Result |
| :-- | :-- |
| npm `droidpilot` | **Taken** — v1.0.3, “Android device automation CLI — AI-driven”, **installs a `droidpilot` binary** (direct CLI-name collision) |
| GitHub repos named *droidpilot* | **30–35**, nearly all 2026 Android-AI/MCP tools (e.g. `youichi-uda/droidpilot` 12★ “Android automation for AI agents … MCP”, listed on Glama & MCP Market; `Mihirokte/droidpilot` “scrcpy multi-touch + UI tree over MCP”) |
| GitHub user/org `DroidPilot` | Taken (unrelated personal account) |
| crates.io / PyPI / winget / Chocolatey | Free |
| `droidpilot.com` | Registered since 2011 (parked) · `.dev` / `.app` appear unregistered |
| Trademark | No DROIDPILOT filing found. “DROID” is a Lucasfilm mark that has been enforced against marks containing it (Addroid, Biodroid); risk is low for an unregistered OSS name, higher if ever commercialised/registered |

**Assessment:** the name works, but in exactly our niche (Android + AI agent + MCP) it is crowded; MCP directories and search would mix DroidPilot with 20+ look-alikes, and `npm i -g droidpilot` installs someone else’s tool.

Alternatives checked the same way (GitHub repos with the name · npm · crates · PyPI):

| Name | GitHub | npm | crates | PyPI | Note |
| :-- | --: | :-: | :-: | :-: | :-- |
| **MirrorPilot** | 5 (none Android; Docker/DNF registry-mirror tools) | free | free | free | **Recommended alternative.** Keeps “Pilot”, keeps continuity with *ADB Mirror* (eases migration & search), no niche collision |
| GlassPilot | 4 (one iPhone AI agent) | free | free | free | Weaker meaning |
| TetherPilot | 0 | free | free | free | Fully clear; “tether” suggests cable-only |
| PhonePilot / PocketPilot / DevicePilot | 19–266 | taken | free | free | Crowded |
| FleetPilot / DeckPilot / PilotDeck / HandPilot | 39–53 | mixed | free | free | Crowded, unrelated domains |

### D0 — Product name (blocking)
- **Option A (recommended): MirrorPilot** — *Mirror. Control. Automate.*; CLI `mirrorpilot`; repo `Kokfu/mirrorpilot`.
- **Option B: keep DroidPilot** as briefed, accepting the npm/GitHub crowding (CLI on npm would conflict only if the user also installs that npm package).
- **Option C:** another name of the owner’s choice — I’ll run the same checks.

All mockups use “DroidPilot” as briefed; the mark (device + pilot arrow) works unchanged for either “Pilot” name. Code is name-agnostic: `src/brand.rs` is the only file to edit.

---

## 3. Product vision (Phase 1)

**One sentence:** *DroidPilot is the lightweight cockpit for Android phones — mirror and control one or a whole bench of devices, automate the boring parts, and let AI agents help under your supervision.*

**30-second test for a non-technical user:** open app → see “Let your computer talk to your phone” → follow 3 illustrated steps → their phone screen appears. No ADB words on that path.

**Three audiences, one product:**
1. *Everyday user* — mirror, screenshot, install an APK, use phone from PC.
2. *Tester / power user* — fleet of 3–30 phones, group control, routines, schedules, recording.
3. *Developer / AI builder* — `--json` CLI, MCP server, scripted fleets, human takeover.

**Principles:** (1) one primary action per surface; (2) progressive disclosure — advanced lives one click away, never on the home screen; (3) color always means something (teal = live link, sky = AI, amber = paused/attention, red = error) and is never the only signal; (4) the human is always visibly in charge of agents; (5) every pixel must pay for its RAM.

---

## 4. Design decisions

| ID | Decision | Rationale | Status |
| :-- | :-- | :-- | :-- |
| D1 | **Visual direction “Cockpit”**: Ink neutrals, single accent *Pilot Teal* `#19D3B4` (light theme `#0B7A68`, 5.3:1), status hues Sky/Amber/Red, 6/10/14 px radii, Segoe UI Variable loaded from `C:\Windows\Fonts` at runtime (0 KB added; falls back to egui default font), stroke icons drawn with egui painter paths (no icon font). Light + dark + follow-system. | Distinct from scrcpy green, Vysor red, RustDesk blue; no gradients/AI tropes; zero binary cost | ⏸ approval |
| D2 | **IA: 5 destinations** in a left rail — Devices (home, includes overview strip), Group Control, Automations, AI Agents, Settings. Agent status + **Take over** pinned in the rail footer on every page. | A separate Overview adds a click before the #1 task for typical 1–10-device fleets; the safety control must be global | ⏸ approval |
| D3 | **Onboarding = empty state** checklist (Tools → USB debugging w/ per-OEM tabs → Connect (auto-advance on detect, explains `unauthorized`) → First mirror → optional Wi-Fi), re-openable from Settings. | Not a modal you lose; uses existing `doctor` + WinGet installer | ⏸ with D1 |
| D4 | **Agent permission tiers** (new): *See* (always on, read tools) · *Control phones* (on by default = today’s behavior) · *Install apps & run automations* (off by default) · optional per-device allow-list. Enforced in `mcp.rs` next to the existing pause guard, stored in `agent_policy.json`; GUI shows last agent action + connected client. **Only ever adds restrictions; never bypasses `PAUSED_BY_HUMAN`.** | Makes “is an agent allowed to touch this phone?” explicit; strengthens security | ⏸ approval (behavior change for `install_apk`/`run_automation` default) |
| D5 | **Migration: copy, never move.** On first launch copy `config.json`, `automations.json`, `agent_pause.json` from `%LOCALAPPDATA%\adb-mirror` → new data dir, once, never overwrite, write a marker; legacy folder untouched. DPAPI notes survive (user-bound, no entropy, byte-copy). | Zero data-loss risk; old version keeps working for rollback | ✅ implemented & tested (`src/brand.rs`), not wired |
| D6 | **Separate binaries from data**: install to `%LOCALAPPDATA%\Programs\DroidPilot\`, data in `%LOCALAPPDATA%\DroidPilot\`. Add `uninstall.ps1` that removes binaries/shortcuts/PATH only and *asks* before touching data. | Safe uninstall; matches Windows conventions | ⏸ approval |
| D7 | **Deprecated alias**: ship `adb-mirror.exe` as a thin shim for ≥ 2 minor releases → runs `droidpilot` with identical args/JSON and prints a one-line deprecation notice to **stderr only** (stdout JSON unchanged). MCP clients configured with `"command": "adb-mirror"` keep working. | CLI/MCP backwards compatibility without polluting JSON | ⬜ |
| D8 | **Keep egui/eframe 0.31 + glow.** No framework change. Enable AccessKit only if measured cost ≤ 300 KB. | Lightweight is the product | ✅ decided |
| D9 | **Split GUI into modules** before restyling (pure refactor commit, no behavior change). | Reviewable diffs; parallel work | ⬜ |
| D10 | **Icon pipeline**: `assets/brand/mirrorpilot-mark.svg` is the master; pre-rendered PNG sizes + multi-size `.ico` committed; embedded into the exe via a `build.rs` resource (build-dependency only); window icon from the same PNG. `install.ps1` stops drawing icons. | Crisp at every size, consistent everywhere | ⬜ |

---

## 5. Implementation roadmap & acceptance criteria

### Phase 3 — Rebrand & migration (after D0)
1. Set final name in `src/brand.rs`; route every literal (`app_data_dir`, screenshots dir, window title, single-instance mutex/window lookup, MCP `serverInfo`, help text, winget script message) through it. *AC: `git grep -i "adb.mirror"` only hits `brand::legacy`, CHANGELOG history, and migration docs.*
2. Wire `migrate_legacy_data` into `app_data_dir()` (first call per process). *AC: existing user launches new build → aliases, notes (decrypt OK), Wi-Fi hosts, automations, pause state all present; old folder unchanged (verified on owner machine with a backup copy).*
3. Cargo: package `droidpilot`, bins `droidpilot` + `droidpilot-gui` + shim `adb-mirror` (D7). *AC: `adb-mirror status --json | ConvertFrom-Json` still works; stderr shows notice.*
4. Single-instance: detect both new and legacy GUI windows to prevent two cockpits fighting over the same devices.
5. Installer/uninstaller (D6), winget manifest `Kokfu.DroidPilot` (old ID kept, marked deprecated), CI zip `droidpilot-vX.Y.Z-windows-x64.zip`. *No release is published and the repo is not renamed without owner approval.*

### Phase 4 — UI/UX (after D1/D2)
1. Refactor split (D9). 2. `theme.rs` tokens + light/dark/system; replace all hard-coded colors. 3. Rail navigation + pages. 4. Device cards + multi-select action bar. 5. Onboarding checklist + per-OEM guide + `unauthorized` explainer. 6. Add-device sheet (USB / Wi-Fi / Pair with code) — QR pairing later. 7. Toast → inline status + progress for long ops. 8. Icons, window icon, exe icon.
*AC:* first mirror reachable with 0 typed commands; every icon-only button has a tooltip + keyboard focus; all text ≥ 4.5:1 in both themes; renders correctly at 100/125/150/200 % scaling and 1366×768 → 3840×2160; perf budget §1.5 met.

### Phase 5 — AI & Integrations (after D4)
Connection page with per-client configs (Claude Desktop, Cursor, ChatGPT/Codex, Antigravity, generic) using the absolute exe path, “Copy” + optional “Add to config for me” (explicit click, backs up the client file first), handshake self-test (spawns `droidpilot mcp`, runs `initialize` + `tools/list`), permission tiers, activity log (`agent_activity.jsonl`, append-only, rotated). *AC: each client config validated by a real handshake on the owner’s machine; paused/blocked calls visibly logged.*

### Phase 6 — Quality & release prep
Test matrix (§7), benchmark rerun vs §1.5, README/GUIDE rewrite with measured-vs-estimated separation, screenshots from the real app, CHANGELOG `1.0.0` (proposed version for the rebrand), release checklist — **publishing waits for owner approval.**

---

## 6. Completed tasks

- ✅ Branch `feature/droidpilot-rebrand` created from `main @ 1546000`.
- ✅ Full repository audit (code, CLI, MCP, sync, automation, installer, CI, docs).
- ✅ Baseline build/test/clippy + size/RAM/CLI-latency measurements (§1.5).
- ✅ Competitor research and DroidPilot name-availability check, with alternatives (§1.4, §2).
- ✅ Brand mark (`assets/brand/mirrorpilot-mark.svg`), small-size legibility check (16–96 px, dark + light).
- ✅ Visual-direction concept (`docs/design/mirrorpilot-concept.html`).
- ✅ `src/brand.rs`: identity constants + `migrate_legacy_data` with 4 unit tests (fresh install, copy-once & legacy untouched & binaries excluded, never-overwrite, pause carried over).

## 7. Test plan & results

| Area | Real device | Simulated / unit | Result |
| :-- | :-: | :-: | :-- |
| Baseline unit tests | — | ✅ | 17/17 pass (+4 new migration tests = 21/21) |
| Clippy `-D warnings` | — | ✅ | clean |
| Data migration | ⬜ owner machine | ✅ temp-dir tests | pass |
| Single-device mirroring (USB, Wi-Fi) | ✅ Wi-Fi (Huawei) | — | pass (steps 1–2; USB not run) |
| Multi-device mirroring (3 Wi-Fi phones available) | ⬜ | — | — |
| Sync Control latency (re-run monkey benchmark) | ⬜ | — | — |
| Automation create/run, macro record | ⬜ | ⬜ | — |
| MCP handshake per client | ⬜ per-app | ✅ scripted `initialize`/`tools/list` + GUI Test connection | pass (20 tools) |
| Human takeover (pause → `PAUSED_BY_HUMAN`) | ✅ read-only calls | ✅ fresh / malformed / existing profiles | pass; permissions + phone limit too |
| CLI backward compat (`adb-mirror` shim, JSON byte-equal) | — | ✅ 22 commands vs v0.7.0 (stdout, stderr, exit code) + MCP tool list | identical |
| Install / uninstall | ⬜ owner machine | ✅ sandbox folders (upgrade from 0.7, keep data, remove data, PATH logic) | pass |
| DPI 100–200 %, resolutions | ⬜ | — | — |
| Performance vs budget | ⬜ | — | — |

Physical hardware available on the bench: 3 Wi-Fi phones (OPPO A76, Huawei nova 2i, Xiaomi 11T); no USB-only run yet. Every result will be labelled *real device* or *simulated*.

## 8. Known issues / risks
- **Name collision** (§2) — must be resolved before any public-facing rename.
- GUI cold-start time not measured yet (needs the owner’s running instance closed).
- Install location (D6, step 3): programs go to `%LOCALAPPDATA%\Programs\MirrorPilot`, and data stays in `%LOCALAPPDATA%\adb-mirror`. On upgrade, `install.ps1` removes the 0.7 program files, shortcuts and PATH entry **without asking** (`-KeepLegacyProgramFiles` opts out). This is flagged for the owner.
- ~~README competitor figures~~: done in step 3. Competitor sizes are marked as estimates, and Porthole (macOS) and OmaDroid (Linux/Omarchy) have their own rows.
- If a user keeps running old ADB Mirror after migrating, its data diverges from DroidPilot’s (copy-once by design; documented in the marker file).

## 9. Next actions
1. **Owner:** decide D0 (name), D1 (visual direction), D2 (IA), D4 (agent permission defaults), D6 (install location).
2. Then: Phase 3 steps 1–4 (one commit each), then D9 refactor, then Phase 4 in the order listed.
3. Close the running GUI once to capture the GUI cold-start baseline.
