//! Real-time multi-device Sync Control via Windows low-level mouse & keyboard hooks.
//!
//! When enabled, any tap, long-press, swipe, scroll, back (right-click), home (middle-click),
//! or key press performed inside ANY synced `scrcpy` window is normalized to `(0.0..1.0, 0.0..1.0)`
//! and broadcast simultaneously to all OTHER devices in the sync group via persistent `adb shell`
//! stdin pipes.

#[cfg(windows)]
mod imp {
    use crate::{escape_adb_input_text, find_adb, map_normalized_coords, new_hidden_command};
    use std::collections::HashMap;
    use std::io::Write;
    use std::process::{Child, ChildStdin, Stdio};
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Mutex, OnceLock};
    use std::thread;
    use std::time::Instant;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_MENU,
        VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetClientRect, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
        PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WindowFromPoint, HHOOK,
        KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN,
        WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONUP,
    };

    #[derive(Debug, Clone)]
    pub struct SyncTarget {
        pub serial: String,
        pub pid: u32,
        pub width: u32,
        pub height: u32,
    }

    #[derive(Debug, Clone)]
    enum SyncEvent {
        Tap {
            source_serial: String,
            nx: f32,
            ny: f32,
            landscape: bool,
        },
        Swipe {
            source_serial: String,
            nx1: f32,
            ny1: f32,
            nx2: f32,
            ny2: f32,
            duration_ms: u32,
            landscape: bool,
        },
        Key {
            source_serial: String,
            keycode: String,
        },
        Text {
            source_serial: String,
            text: String,
        },
    }

    struct DragState {
        source_serial: String,
        hwnd: isize,
        start_nx: f32,
        start_ny: f32,
        landscape: bool,
        started_at: Instant,
    }

    struct GlobalSyncState {
        targets: Mutex<Vec<SyncTarget>>,
        sender: Mutex<Option<Sender<SyncEvent>>>,
        drag: Mutex<Option<DragState>>,
        enabled: AtomicBool,
        hook_thread_id: AtomicU32,
        synced_actions: AtomicU64,
    }

    fn global_state() -> &'static GlobalSyncState {
        static STATE: OnceLock<GlobalSyncState> = OnceLock::new();
        STATE.get_or_init(|| GlobalSyncState {
            targets: Mutex::new(Vec::new()),
            sender: Mutex::new(None),
            drag: Mutex::new(None),
            enabled: AtomicBool::new(false),
            hook_thread_id: AtomicU32::new(0),
            synced_actions: AtomicU64::new(0),
        })
    }

    fn hwnd_to_target(hwnd: HWND) -> Option<SyncTarget> {
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if pid == 0 {
            return None;
        }
        let guard = global_state().targets.try_lock().ok()?;
        guard.iter().find(|t| t.pid == pid).cloned()
    }

    fn client_norm_coords(hwnd: HWND, screen_pt: POINT) -> Option<(f32, f32, bool)> {
        unsafe {
            let mut rect: RECT = std::mem::zeroed();
            if GetClientRect(hwnd, &mut rect) == 0 {
                return None;
            }
            let width = rect.right - rect.left;
            let height = rect.bottom - rect.top;
            if width <= 20 || height <= 20 {
                return None;
            }
            let mut top_left = POINT { x: 0, y: 0 };
            if ClientToScreen(hwnd, &mut top_left) == 0 {
                return None;
            }
            let local_x = screen_pt.x - top_left.x;
            let local_y = screen_pt.y - top_left.y;
            if local_x < 0 || local_y < 0 || local_x > width || local_y > height {
                return None;
            }
            let nx = (local_x as f32 / width as f32).clamp(0.0, 1.0);
            let ny = (local_y as f32 / height as f32).clamp(0.0, 1.0);
            Some((nx, ny, width > height))
        }
    }

    fn emit_event(ev: SyncEvent) {
        if let Ok(guard) = global_state().sender.try_lock() {
            if let Some(ref tx) = *guard {
                let _ = tx.send(ev);
            }
        }
    }

    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && global_state().enabled.load(Ordering::Relaxed) {
            let msg = wparam as u32;
            let ms = &*(lparam as *const MSLLHOOKSTRUCT);
            let pt = ms.pt;

            match msg {
                WM_LBUTTONDOWN => {
                    let hwnd = WindowFromPoint(pt);
                    if let Some(target) = hwnd_to_target(hwnd) {
                        if let Some((nx, ny, landscape)) = client_norm_coords(hwnd, pt) {
                            if let Ok(mut drag) = global_state().drag.try_lock() {
                                *drag = Some(DragState {
                                    source_serial: target.serial,
                                    hwnd: hwnd as isize,
                                    start_nx: nx,
                                    start_ny: ny,
                                    landscape,
                                    started_at: Instant::now(),
                                });
                            }
                        }
                    }
                }
                WM_LBUTTONUP => {
                    let active = global_state()
                        .drag
                        .try_lock()
                        .ok()
                        .and_then(|mut g| g.take());
                    if let Some(drag) = active {
                        let hwnd = drag.hwnd as HWND;
                        let (end_nx, end_ny, landscape) = client_norm_coords(hwnd, pt)
                            .unwrap_or((drag.start_nx, drag.start_ny, drag.landscape));
                        let dx = (end_nx - drag.start_nx).abs();
                        let dy = (end_ny - drag.start_ny).abs();
                        let dist = (dx * dx + dy * dy).sqrt();
                        let dur_ms = drag.started_at.elapsed().as_millis() as u32;

                        if dist < 0.012 && dur_ms >= 600 {
                            // Genuine long-press (held still >= 600ms)
                            emit_event(SyncEvent::Swipe {
                                source_serial: drag.source_serial,
                                nx1: drag.start_nx,
                                ny1: drag.start_ny,
                                nx2: drag.start_nx,
                                ny2: drag.start_ny,
                                duration_ms: dur_ms.clamp(600, 2000),
                                landscape,
                            });
                        } else if dist < 0.025 {
                            // Clean tap (avoid short/slow micro-drags becoming long-presses on 720p)
                            emit_event(SyncEvent::Tap {
                                source_serial: drag.source_serial,
                                nx: drag.start_nx,
                                ny: drag.start_ny,
                                landscape,
                            });
                        } else {
                            // Snappy fling/scroll swipe: capping to 110..260ms prevents Android
                            // launchers from misinterpreting slow drags as icon long-press/uninstall.
                            emit_event(SyncEvent::Swipe {
                                source_serial: drag.source_serial,
                                nx1: drag.start_nx,
                                ny1: drag.start_ny,
                                nx2: end_nx,
                                ny2: end_ny,
                                duration_ms: dur_ms.clamp(110, 260),
                                landscape,
                            });
                        }
                    }
                }
                WM_RBUTTONUP => {
                    let hwnd = WindowFromPoint(pt);
                    if let Some(target) = hwnd_to_target(hwnd) {
                        if client_norm_coords(hwnd, pt).is_some() {
                            emit_event(SyncEvent::Key {
                                source_serial: target.serial,
                                keycode: "KEYCODE_BACK".to_string(),
                            });
                        }
                    }
                }
                WM_MBUTTONUP => {
                    let hwnd = WindowFromPoint(pt);
                    if let Some(target) = hwnd_to_target(hwnd) {
                        if client_norm_coords(hwnd, pt).is_some() {
                            emit_event(SyncEvent::Key {
                                source_serial: target.serial,
                                keycode: "KEYCODE_HOME".to_string(),
                            });
                        }
                    }
                }
                WM_MOUSEWHEEL => {
                    let hwnd = WindowFromPoint(pt);
                    if let Some(target) = hwnd_to_target(hwnd) {
                        if let Some((_nx, _ny, landscape)) = client_norm_coords(hwnd, pt) {
                            let delta = (ms.mouseData >> 16) as i16;
                            // Use safe center-line swipe so mouse-wheel scrolling never hits edge icons
                            let (ny1, ny2) = if delta > 0 {
                                (0.32_f32, 0.68_f32)
                            } else {
                                (0.68_f32, 0.32_f32)
                            };
                            emit_event(SyncEvent::Swipe {
                                source_serial: target.serial,
                                nx1: 0.50,
                                ny1,
                                nx2: 0.50,
                                ny2,
                                duration_ms: 180,
                                landscape,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    unsafe fn is_key_down(vk: u16) -> bool {
        (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0
    }

    unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0
            && wparam as u32 == WM_KEYDOWN
            && global_state().enabled.load(Ordering::Relaxed)
        {
            let fg = GetForegroundWindow();
            if let Some(target) = hwnd_to_target(fg) {
                // Skip Ctrl/Alt shortcuts (like Alt+F, Ctrl+C) so scrcpy shortcuts don't misfire
                if !is_key_down(VK_CONTROL) && !is_key_down(VK_MENU) {
                    let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
                    let vk = kb.vkCode as u16;
                    let shift = is_key_down(VK_SHIFT);

                    let mapped_key = match vk {
                        x if x == VK_RETURN => Some("KEYCODE_ENTER"),
                        x if x == VK_BACK => Some("KEYCODE_DEL"),
                        x if x == VK_DELETE => Some("KEYCODE_FORWARD_DEL"),
                        x if x == VK_ESCAPE => Some("KEYCODE_BACK"),
                        x if x == VK_TAB => Some("KEYCODE_TAB"),
                        x if x == VK_SPACE => Some("KEYCODE_SPACE"),
                        x if x == VK_LEFT => Some("KEYCODE_DPAD_LEFT"),
                        x if x == VK_RIGHT => Some("KEYCODE_DPAD_RIGHT"),
                        x if x == VK_UP => Some("KEYCODE_DPAD_UP"),
                        x if x == VK_DOWN => Some("KEYCODE_DPAD_DOWN"),
                        _ => None,
                    };

                    if let Some(kc) = mapped_key {
                        emit_event(SyncEvent::Key {
                            source_serial: target.serial,
                            keycode: kc.to_string(),
                        });
                    } else if let Some(ch) = vk_to_ascii(vk, shift) {
                        emit_event(SyncEvent::Text {
                            source_serial: target.serial,
                            text: ch.to_string(),
                        });
                    }
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    fn vk_to_ascii(vk: u16, shift: bool) -> Option<char> {
        match vk {
            0x30..=0x39 => {
                let idx = (vk - 0x30) as usize;
                let normal = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
                let shifted = [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];
                Some(if shift { shifted[idx] } else { normal[idx] })
            }
            0x41..=0x5A => {
                let base = (b'a' + (vk - 0x41) as u8) as char;
                Some(if shift {
                    base.to_ascii_uppercase()
                } else {
                    base
                })
            }
            0x60..=0x69 => Some((b'0' + (vk - 0x60) as u8) as char), // Numpad 0-9
            0xBD => Some(if shift { '_' } else { '-' }),
            0xBB => Some(if shift { '+' } else { '=' }),
            0xBE => Some(if shift { '>' } else { '.' }),
            0xBC => Some(if shift { '<' } else { ',' }),
            0xBF => Some(if shift { '?' } else { '/' }),
            0xBA => Some(if shift { ':' } else { ';' }),
            _ => None,
        }
    }

    struct ShellConn {
        child: Child,
        stdin: ChildStdin,
    }

    impl ShellConn {
        fn spawn(serial: &str) -> Option<Self> {
            let adb = find_adb()?;
            let mut child = new_hidden_command(&adb)
                .args(["-s", serial, "shell"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()?;
            let stdin = child.stdin.take()?;
            Some(Self { child, stdin })
        }

        fn send_line(&mut self, line: &str) -> bool {
            writeln!(self.stdin, "{line}").is_ok() && self.stdin.flush().is_ok()
        }
    }

    impl Drop for ShellConn {
        fn drop(&mut self) {
            let _ = writeln!(self.stdin, "exit");
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn run_broadcaster(rx: Receiver<SyncEvent>) {
        let mut pool: HashMap<String, ShellConn> = HashMap::new();

        while let Ok(ev) = rx.recv() {
            let targets = global_state()
                .targets
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();

            let source_serial = match &ev {
                SyncEvent::Tap { source_serial, .. }
                | SyncEvent::Swipe { source_serial, .. }
                | SyncEvent::Key { source_serial, .. }
                | SyncEvent::Text { source_serial, .. } => source_serial.as_str(),
            };

            let others: Vec<SyncTarget> = targets
                .into_iter()
                .filter(|t| t.serial != source_serial)
                .collect();

            if others.is_empty() {
                continue;
            }

            // Keep pool clean of removed targets
            pool.retain(|s, _| others.iter().any(|t| &t.serial == s) || s == source_serial);

            // Build per-target shell commands
            let cmds: Vec<(String, String)> = others
                .iter()
                .map(|t| {
                    let cmd = match &ev {
                        SyncEvent::Tap { nx, ny, landscape, .. } => {
                            let (x, y) = map_normalized_coords(t.width, t.height, *nx, *ny, *landscape);
                            format!("input tap {x} {y} &")
                        }
                        SyncEvent::Swipe {
                            nx1,
                            ny1,
                            nx2,
                            ny2,
                            duration_ms,
                            landscape,
                            ..
                        } => {
                            let (mut x1, mut y1) =
                                map_normalized_coords(t.width, t.height, *nx1, *ny1, *landscape);
                            let (mut x2, mut y2) =
                                map_normalized_coords(t.width, t.height, *nx2, *ny2, *landscape);
                            // If this is a real directional swipe (not a stationary long-press),
                            // guarantee >= 100px travel so 720p screens never drop below Android touchSlop.
                            let is_directional = (*nx1 - *nx2).abs() > 0.001 || (*ny1 - *ny2).abs() > 0.001;
                            if is_directional {
                                let dx = x2 as f32 - x1 as f32;
                                let dy = y2 as f32 - y1 as f32;
                                let px_dist = (dx * dx + dy * dy).sqrt();
                                if px_dist > 1.0 && px_dist < 100.0 {
                                    let scale = 100.0 / px_dist;
                                    let (max_w, max_h) = if *landscape {
                                        (t.width.max(t.height) as f32 - 1.0, t.width.min(t.height) as f32 - 1.0)
                                    } else {
                                        (t.width.min(t.height) as f32 - 1.0, t.width.max(t.height) as f32 - 1.0)
                                    };
                                    let mx = (x1 as f32 + x2 as f32) * 0.5;
                                    let my = (y1 as f32 + y2 as f32) * 0.5;
                                    x1 = (mx - dx * 0.5 * scale).clamp(0.0, max_w).round() as u32;
                                    y1 = (my - dy * 0.5 * scale).clamp(0.0, max_h).round() as u32;
                                    x2 = (mx + dx * 0.5 * scale).clamp(0.0, max_w).round() as u32;
                                    y2 = (my + dy * 0.5 * scale).clamp(0.0, max_h).round() as u32;
                                }
                            }
                            format!("input swipe {x1} {y1} {x2} {y2} {duration_ms} &")
                        }
                        SyncEvent::Key { keycode, .. } => {
                            format!("input keyevent {keycode} &")
                        }
                        SyncEvent::Text { text, .. } => {
                            format!("input text {} &", escape_adb_input_text(text))
                        }
                    };
                    (t.serial.clone(), cmd)
                })
                .collect();

            for (serial, cmd) in cmds {
                let ok = if let Some(conn) = pool.get_mut(&serial) {
                    conn.send_line(&cmd)
                } else {
                    false
                };
                if !ok {
                    if let Some(mut fresh) = ShellConn::spawn(&serial) {
                        let _ = fresh.send_line(&cmd);
                        pool.insert(serial, fresh);
                    }
                }
            }

            global_state()
                .synced_actions
                .fetch_add(1, Ordering::Relaxed);
        }
    }

    pub struct SyncController;

    impl SyncController {
        pub fn new() -> Self {
            Self
        }

        pub fn is_enabled(&self) -> bool {
            global_state().enabled.load(Ordering::Relaxed)
        }

        pub fn synced_action_count(&self) -> u64 {
            global_state().synced_actions.load(Ordering::Relaxed)
        }

        pub fn update_targets(&self, targets: Vec<SyncTarget>) {
            if let Ok(mut guard) = global_state().targets.lock() {
                *guard = targets;
            }
        }

        pub fn set_enabled(&self, enable: bool) {
            let state = global_state();
            if enable == state.enabled.load(Ordering::Relaxed) {
                return;
            }

            if enable {
                let (tx, rx) = mpsc::channel::<SyncEvent>();
                if let Ok(mut guard) = state.sender.lock() {
                    *guard = Some(tx);
                }
                state.enabled.store(true, Ordering::SeqCst);

                thread::spawn(move || run_broadcaster(rx));

                thread::spawn(move || unsafe {
                    let tid = GetCurrentThreadId();
                    global_state().hook_thread_id.store(tid, Ordering::SeqCst);

                    let mouse_hook: HHOOK =
                        SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), std::ptr::null_mut(), 0);
                    let kb_hook: HHOOK = SetWindowsHookExW(
                        WH_KEYBOARD_LL,
                        Some(keyboard_proc),
                        std::ptr::null_mut(),
                        0,
                    );

                    let mut msg: MSG = std::mem::zeroed();
                    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}

                    if !mouse_hook.is_null() {
                        UnhookWindowsHookEx(mouse_hook);
                    }
                    if !kb_hook.is_null() {
                        UnhookWindowsHookEx(kb_hook);
                    }
                    global_state().hook_thread_id.store(0, Ordering::SeqCst);
                });
            } else {
                state.enabled.store(false, Ordering::SeqCst);
                if let Ok(mut guard) = state.sender.lock() {
                    *guard = None; // Closes channel so broadcaster thread drops ShellConns & exits
                }
                if let Ok(mut drag) = state.drag.lock() {
                    *drag = None;
                }
                let tid = state.hook_thread_id.load(Ordering::SeqCst);
                if tid != 0 {
                    unsafe {
                        PostThreadMessageW(tid, WM_QUIT, 0, 0);
                    }
                }
            }
        }
    }

    impl Default for SyncController {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Drop for SyncController {
        fn drop(&mut self) {
            self.set_enabled(false);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    #[derive(Debug, Clone)]
    pub struct SyncTarget {
        pub serial: String,
        pub pid: u32,
        pub width: u32,
        pub height: u32,
    }

    #[derive(Default)]
    pub struct SyncController;

    impl SyncController {
        pub fn new() -> Self {
            Self
        }
        pub fn is_enabled(&self) -> bool {
            false
        }
        pub fn synced_action_count(&self) -> u64 {
            0
        }
        pub fn update_targets(&self, _targets: Vec<SyncTarget>) {}
        pub fn set_enabled(&self, _enable: bool) {}
    }
}

pub use imp::{SyncController, SyncTarget};
