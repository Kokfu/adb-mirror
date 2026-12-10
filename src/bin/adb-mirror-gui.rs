#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use adb_mirror::automation::{
    detect_any_open_app, list_device_packages, load_automations, run_automation, save_automations,
    Automation, AutomationStep, StepExecutionReport,
};
use adb_mirror::sync::{SyncController, SyncTarget};
use adb_mirror::{
    acquire_single_instance_or_focus, adb_connect, adb_disconnect, adb_pair, broadcast_click_text,
    broadcast_install_apk, broadcast_keyevent, broadcast_push_file, broadcast_scroll,
    broadcast_unlock, capture_screenshot, enable_wireless_adb, find_adb, find_scrcpy,
    forget_wifi_host, is_agent_paused, last_session_disconnected_unexpectedly,
    launch_winget_prereq_install, list_devices, load_config, open_screenshots_folder, save_config,
    set_agent_paused, set_device_alias, set_device_note, start_all, start_mirror, stop_all,
    stop_mirror, tile_mirror_windows, DeviceInfo, MirrorOptions, Transport,
};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(PartialEq, Eq, Clone, Copy)]
enum ActiveTab {
    Devices,
    Automations,
}

enum WorkerCmd {
    Refresh,
    Start {
        serial: String,
        label: String,
        opts: MirrorOptions,
    },
    Reconnect {
        serial: String,
        label: String,
        opts: MirrorOptions,
    },
    StartAll {
        opts: MirrorOptions,
        force: bool,
    },
    Stop(String),
    StopAll,
    Connect(String),
    Pair {
        address: String,
        code: String,
    },
    Disconnect(String),
    EnableWireless(String),
    Screenshot(String),
    BroadcastKey {
        serials: Vec<String>,
        keycode: String,
    },
    BroadcastScroll {
        serials: Vec<String>,
        direction: String,
    },
    BroadcastClickText {
        serials: Vec<String>,
        query: String,
    },
    BroadcastUnlock(Vec<String>),
    BatchInstallApk {
        serials: Vec<String>,
        path: PathBuf,
    },
    BatchPushFile {
        serials: Vec<String>,
        path: PathBuf,
    },
    LoadPackages(String),
    DetectOpenApp {
        serials: Vec<String>,
        auto_idx: usize,
        step_idx: usize,
    },
}

enum WorkerEvent {
    Devices {
        devices: Result<Vec<DeviceInfo>, String>,
        saved_wifi_hosts: Vec<String>,
        device_aliases: HashMap<String, String>,
        device_notes: HashMap<String, String>,
        adb_ready: bool,
        scrcpy_ready: bool,
    },
    Toast {
        ok: bool,
        message: String,
    },
    PackagesLoaded(Vec<String>),
    OpenAppDetected {
        auto_idx: usize,
        step_idx: usize,
        package: String,
    },
    AutomationProgress {
        loop_index: u32,
        step_index: usize,
        summary: String,
        completed_report: Option<StepExecutionReport>,
    },
    AutomationFinished {
        name: String,
        cancelled: bool,
        steps_executed: usize,
    },
}

struct Toast {
    ok: bool,
    message: String,
    created: Instant,
}

struct MirrorApp {
    cmd_tx: Sender<WorkerCmd>,
    evt_tx: Sender<WorkerEvent>,
    evt_rx: Receiver<WorkerEvent>,
    active_tab: ActiveTab,
    sync_ctrl: SyncController,
    sync_excluded: HashSet<String>,
    wanted_mirrors: HashSet<String>,
    reconnect_state: HashMap<String, (Instant, u8)>,
    devices: Vec<DeviceInfo>,
    last_error: Option<String>,
    toast: Option<Toast>,
    options: MirrorOptions,
    wifi_input: String,
    tap_text_input: String,
    show_pair_bar: bool,
    pair_addr_input: String,
    pair_code_input: String,
    editing_serial: Option<String>,
    editing_name: String,
    editing_note_serial: Option<String>,
    editing_note_text: String,
    revealed_notes: HashSet<String>,
    show_settings: bool,
    show_shortcuts: bool,
    agent_paused: bool,
    // No-code Automations state
    automations: Vec<Automation>,
    selected_auto_idx: usize,
    installed_packages: Vec<String>,
    auto_running: bool,
    auto_cancel: Arc<AtomicBool>,
    auto_active_step: Option<(u32, usize, String)>,
    auto_run_logs: Vec<StepExecutionReport>,
    schedule_last_run: HashMap<String, Instant>,
    show_import_box: bool,
    import_json_text: String,
    last_poll: Instant,
    auto_mirrored_once: bool,
    adb_ready: bool,
    scrcpy_ready: bool,
}

impl MirrorApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_theme(&cc.egui_ctx);

        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
        let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();
        let evt_tx_worker = evt_tx.clone();
        let ctx = cc.egui_ctx.clone();

        thread::spawn(move || {
            let evt_tx = evt_tx_worker;
            let emit_refresh = |tx: &Sender<WorkerEvent>| {
                let devices = list_devices();
                let cfg = load_config();
                let _ = tx.send(WorkerEvent::Devices {
                    devices,
                    saved_wifi_hosts: cfg.saved_wifi_hosts,
                    device_aliases: cfg.device_aliases,
                    device_notes: cfg.device_notes,
                    adb_ready: find_adb().is_some(),
                    scrcpy_ready: find_scrcpy().is_some(),
                });
            };

            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    WorkerCmd::Refresh => emit_refresh(&evt_tx),
                    WorkerCmd::Start {
                        serial,
                        label,
                        opts,
                    } => {
                        let ev = match start_mirror(&serial, Some(&label), &opts, false) {
                            Ok(r) => WorkerEvent::Toast {
                                ok: true,
                                message: r.message,
                            },
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                        emit_refresh(&evt_tx);
                    }
                    WorkerCmd::Reconnect {
                        serial,
                        label,
                        opts,
                    } => {
                        // Let HyperOS/Android finish resetting ADB after lockscreen unlock
                        thread::sleep(Duration::from_millis(1200));
                        if serial.contains(':') {
                            let _ = adb_connect(&serial);
                        }
                        let ev = match start_mirror(&serial, Some(&label), &opts, true) {
                            Ok(r) => WorkerEvent::Toast {
                                ok: true,
                                message: format!("Reconnected {label} (PID {})", r.pid.unwrap_or(0)),
                            },
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: format!("Reconnect failed for {label}: {e}"),
                            },
                        };
                        let _ = evt_tx.send(ev);
                        emit_refresh(&evt_tx);
                    }
                    WorkerCmd::StartAll { opts, force } => {
                        let ev = match start_all(&opts, force) {
                            Ok(results) => {
                                if results.is_empty() {
                                    WorkerEvent::Toast {
                                        ok: false,
                                        message: "No online ADB devices to mirror.".to_string(),
                                    }
                                } else {
                                    let started = results.iter().filter(|r| r.started).count();
                                    let running =
                                        results.iter().filter(|r| r.already_running).count();
                                    let failed = results
                                        .iter()
                                        .filter(|r| !r.started && !r.already_running)
                                        .count();
                                    WorkerEvent::Toast {
                                        ok: failed == 0,
                                        message: format!(
                                            "Started {started}, already running {running}, failed {failed}"
                                        ),
                                    }
                                }
                            }
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                        emit_refresh(&evt_tx);
                    }
                    WorkerCmd::Stop(serial) => {
                        let ev = match stop_mirror(&serial) {
                            Ok(r) => WorkerEvent::Toast {
                                ok: true,
                                message: r.message,
                            },
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                        emit_refresh(&evt_tx);
                    }
                    WorkerCmd::StopAll => {
                        let ev = match stop_all() {
                            Ok(results) => {
                                let count = results.iter().filter(|r| r.stopped).count();
                                WorkerEvent::Toast {
                                    ok: true,
                                    message: if count == 0 {
                                        "No active mirror sessions to stop.".to_string()
                                    } else {
                                        format!("Stopped {count} mirror session(s).")
                                    },
                                }
                            }
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                        emit_refresh(&evt_tx);
                    }
                    WorkerCmd::Connect(addr) => {
                        let ev = match adb_connect(&addr) {
                            Ok(msg) => WorkerEvent::Toast {
                                ok: true,
                                message: msg,
                            },
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                        emit_refresh(&evt_tx);
                    }
                    WorkerCmd::Pair { address, code } => {
                        let ev = match adb_pair(&address, &code) {
                            Ok(msg) => WorkerEvent::Toast {
                                ok: true,
                                message: msg,
                            },
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                        emit_refresh(&evt_tx);
                    }
                    WorkerCmd::Disconnect(addr) => {
                        let ev = match adb_disconnect(Some(&addr)) {
                            Ok(msg) => WorkerEvent::Toast {
                                ok: true,
                                message: msg,
                            },
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                        emit_refresh(&evt_tx);
                    }
                    WorkerCmd::EnableWireless(serial) => {
                        let ev = match enable_wireless_adb(&serial, 5555) {
                            Ok(target) => WorkerEvent::Toast {
                                ok: true,
                                message: format!("Wireless ADB ready at {target} — you can unplug USB"),
                            },
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                        emit_refresh(&evt_tx);
                    }
                    WorkerCmd::Screenshot(serial) => {
                        let ev = match capture_screenshot(&serial, None) {
                            Ok(path) => {
                                let fname = path
                                    .file_name()
                                    .map(|f| f.to_string_lossy().to_string())
                                    .unwrap_or_else(|| path.display().to_string());
                                WorkerEvent::Toast {
                                    ok: true,
                                    message: format!("Screenshot saved: {fname}"),
                                }
                            }
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                    }
                    WorkerCmd::BroadcastKey { serials, keycode } => {
                        let ev = match broadcast_keyevent(&serials, &keycode) {
                            Ok(results) => {
                                let ok_cnt = results.iter().filter(|r| r.ok).count();
                                WorkerEvent::Toast {
                                    ok: ok_cnt == results.len(),
                                    message: format!(
                                        "Sent {keycode} to {ok_cnt}/{} device(s)",
                                        results.len()
                                    ),
                                }
                            }
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                    }
                    WorkerCmd::BroadcastScroll { serials, direction } => {
                        let ev = match broadcast_scroll(&serials, &direction, false) {
                            Ok(results) => {
                                let ok_cnt = results.iter().filter(|r| r.ok).count();
                                WorkerEvent::Toast {
                                    ok: ok_cnt == results.len(),
                                    message: format!(
                                        "Scrolled {direction} on {ok_cnt}/{} device(s)",
                                        results.len()
                                    ),
                                }
                            }
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                    }
                    WorkerCmd::BroadcastClickText { serials, query } => {
                        let ev = match broadcast_click_text(&serials, &query, false) {
                            Ok(results) => {
                                let ok_cnt = results.iter().filter(|r| r.ok).count();
                                let detail = results
                                    .iter()
                                    .filter(|r| !r.ok)
                                    .map(|r| format!("{}: {}", r.serial, r.message))
                                    .collect::<Vec<_>>()
                                    .join("; ");
                                let msg = if detail.is_empty() {
                                    format!("Tapped '{query}' on {ok_cnt}/{} device(s)", results.len())
                                } else {
                                    format!(
                                        "Tapped '{query}' on {ok_cnt}/{} ({detail})",
                                        results.len()
                                    )
                                };
                                WorkerEvent::Toast {
                                    ok: ok_cnt > 0,
                                    message: msg,
                                }
                            }
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                    }
                    WorkerCmd::BroadcastUnlock(serials) => {
                        let ev = match broadcast_unlock(&serials, None) {
                            Ok(results) => {
                                let ok_cnt = results.iter().filter(|r| r.ok).count();
                                let detail = results
                                    .iter()
                                    .map(|r| format!("{}: {}", r.serial, r.message))
                                    .collect::<Vec<_>>()
                                    .join(" | ");
                                WorkerEvent::Toast {
                                    ok: ok_cnt == results.len(),
                                    message: format!("Unlock {ok_cnt}/{}: {detail}", results.len()),
                                }
                            }
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                    }
                    WorkerCmd::BatchInstallApk { serials, path } => {
                        let ev = match broadcast_install_apk(&serials, &path) {
                            Ok(results) => {
                                let ok_cnt = results.iter().filter(|r| r.ok).count();
                                WorkerEvent::Toast {
                                    ok: ok_cnt == results.len(),
                                    message: format!(
                                        "APK installed on {ok_cnt}/{} device(s)",
                                        results.len()
                                    ),
                                }
                            }
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                    }
                    WorkerCmd::BatchPushFile { serials, path } => {
                        let ev = match broadcast_push_file(&serials, &path, "/sdcard/Download/") {
                            Ok(results) => {
                                let ok_cnt = results.iter().filter(|r| r.ok).count();
                                WorkerEvent::Toast {
                                    ok: ok_cnt == results.len(),
                                    message: format!(
                                        "Pushed file to /sdcard/Download/ on {ok_cnt}/{} device(s)",
                                        results.len()
                                    ),
                                }
                            }
                            Err(e) => WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            },
                        };
                        let _ = evt_tx.send(ev);
                    }
                    WorkerCmd::LoadPackages(serial) => match list_device_packages(&serial) {
                        Ok(pkgs) => {
                            let count = pkgs.len();
                            let _ = evt_tx.send(WorkerEvent::PackagesLoaded(pkgs));
                            let _ = evt_tx.send(WorkerEvent::Toast {
                                ok: true,
                                message: format!("Loaded {count} installed app packages"),
                            });
                        }
                        Err(e) => {
                            let _ = evt_tx.send(WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            });
                        }
                    },
                    WorkerCmd::DetectOpenApp {
                        serials,
                        auto_idx,
                        step_idx,
                    } => match detect_any_open_app(&serials) {
                        Ok((serial, package)) => {
                            let _ = evt_tx.send(WorkerEvent::OpenAppDetected {
                                auto_idx,
                                step_idx,
                                package: package.clone(),
                            });
                            let _ = evt_tx.send(WorkerEvent::Toast {
                                ok: true,
                                message: format!("Detected open app '{package}' from {serial}"),
                            });
                        }
                        Err(e) => {
                            let _ = evt_tx.send(WorkerEvent::Toast {
                                ok: false,
                                message: e,
                            });
                        }
                    },
                }
                ctx.request_repaint();
            }
        });

        let options = load_config();
        let automations = load_automations();
        let mut schedule_last_run = HashMap::new();
        for a in &automations {
            if a.schedule_mins > 0 {
                schedule_last_run.insert(a.id.clone(), Instant::now());
            }
        }
        let _ = cmd_tx.send(WorkerCmd::Refresh);

        Self {
            cmd_tx,
            evt_tx,
            evt_rx,
            active_tab: ActiveTab::Devices,
            sync_ctrl: SyncController::new(),
            sync_excluded: HashSet::new(),
            wanted_mirrors: HashSet::new(),
            reconnect_state: HashMap::new(),
            devices: Vec::new(),
            last_error: None,
            toast: None,
            options,
            wifi_input: String::new(),
            tap_text_input: String::new(),
            show_pair_bar: false,
            pair_addr_input: String::new(),
            pair_code_input: String::new(),
            editing_serial: None,
            editing_name: String::new(),
            editing_note_serial: None,
            editing_note_text: String::new(),
            revealed_notes: HashSet::new(),
            show_settings: false,
            show_shortcuts: false,
            agent_paused: is_agent_paused(),
            automations,
            selected_auto_idx: 0,
            installed_packages: Vec::new(),
            auto_running: false,
            auto_cancel: Arc::new(AtomicBool::new(false)),
            auto_active_step: None,
            auto_run_logs: Vec::new(),
            schedule_last_run,
            show_import_box: false,
            import_json_text: String::new(),
            last_poll: Instant::now(),
            auto_mirrored_once: false,
            adb_ready: find_adb().is_some(),
            scrcpy_ready: find_scrcpy().is_some(),
        }
    }

    fn send(&mut self, cmd: WorkerCmd) {
        match &cmd {
            WorkerCmd::Start { serial, .. } => {
                self.wanted_mirrors.insert(serial.clone());
                self.reconnect_state.remove(serial);
            }
            WorkerCmd::StartAll { .. } => {
                for d in &self.devices {
                    if d.online {
                        self.wanted_mirrors.insert(d.serial.clone());
                        self.reconnect_state.remove(&d.serial);
                    }
                }
            }
            WorkerCmd::Stop(serial) => {
                self.wanted_mirrors.remove(serial);
                self.reconnect_state.remove(serial);
            }
            WorkerCmd::StopAll => {
                self.wanted_mirrors.clear();
                self.reconnect_state.clear();
            }
            _ => {}
        }
        let _ = self.cmd_tx.send(cmd);
    }

    fn persist_options(&self) {
        let _ = save_config(&self.options);
    }

    fn set_toast(&mut self, ok: bool, message: impl Into<String>) {
        self.toast = Some(Toast {
            ok,
            message: message.into(),
            created: Instant::now(),
        });
    }

    fn push_sync_targets(&self) {
        let targets: Vec<SyncTarget> = self
            .devices
            .iter()
            .filter(|d| d.online && d.mirroring && !self.sync_excluded.contains(&d.serial))
            .filter_map(|d| {
                let pid = d.mirror_pid?;
                let (w, h) = d.screen_size.unwrap_or((1080, 2340));
                Some(SyncTarget {
                    serial: d.serial.clone(),
                    pid,
                    width: w,
                    height: h,
                })
            })
            .collect();
        self.sync_ctrl.update_targets(targets);
    }

    fn synced_online_serials(&self) -> Vec<String> {
        self.devices
            .iter()
            .filter(|d| d.online && !self.sync_excluded.contains(&d.serial))
            .map(|d| d.serial.clone())
            .collect()
    }

    fn poll_events(&mut self) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::Devices {
                    devices,
                    saved_wifi_hosts,
                    device_aliases,
                    device_notes,
                    adb_ready,
                    scrcpy_ready,
                } => {
                    self.options.saved_wifi_hosts = saved_wifi_hosts;
                    if self.editing_serial.is_none() {
                        self.options.device_aliases = device_aliases;
                    }
                    if self.editing_note_serial.is_none() {
                        self.options.device_notes = device_notes;
                    }
                    self.adb_ready = adb_ready;
                    self.scrcpy_ready = scrcpy_ready;
                    match devices {
                        Ok(list) => {
                            self.last_error = None;
                            // Track any sessions already active (e.g. started via CLI or previous run)
                            for d in &list {
                                if d.mirroring {
                                    self.wanted_mirrors.insert(d.serial.clone());
                                    // Reset retry count once stably mirrored for >6s
                                    if let Some((last_t, _)) = self.reconnect_state.get(&d.serial) {
                                        if last_t.elapsed() >= Duration::from_secs(6) {
                                            self.reconnect_state.remove(&d.serial);
                                        }
                                    }
                                }
                            }
                            self.devices = list;
                            self.push_sync_targets();

                            // Smart Auto-Reconnect: if a mirrored device dropped unexpectedly
                            // (e.g. Xiaomi HyperOS lockscreen unlock reset) while still online,
                            // reopen it automatically. Manual window closes (X) stay closed.
                            if self.options.auto_reconnect {
                                let mut to_reconnect: Vec<(String, String, u8)> = Vec::new();
                                let mut drop_wanted: Vec<String> = Vec::new();
                                for d in &self.devices {
                                    if d.online
                                        && !d.mirroring
                                        && self.wanted_mirrors.contains(&d.serial)
                                    {
                                        if last_session_disconnected_unexpectedly(&d.serial) {
                                            let (cooled_down, attempts) = self
                                                .reconnect_state
                                                .get(&d.serial)
                                                .map(|(t, c)| {
                                                    (t.elapsed() >= Duration::from_secs(4), *c)
                                                })
                                                .unwrap_or((true, 0));
                                            if attempts >= 3 {
                                                drop_wanted.push(d.serial.clone());
                                            } else if cooled_down {
                                                to_reconnect.push((
                                                    d.serial.clone(),
                                                    d.display_name(),
                                                    attempts + 1,
                                                ));
                                            }
                                        } else {
                                            // User closed the scrcpy window manually with X
                                            drop_wanted.push(d.serial.clone());
                                        }
                                    }
                                }
                                for s in drop_wanted {
                                    self.wanted_mirrors.remove(&s);
                                    self.reconnect_state.remove(&s);
                                }
                                for (serial, label, attempt) in to_reconnect {
                                    self.reconnect_state
                                        .insert(serial.clone(), (Instant::now(), attempt));
                                    self.set_toast(
                                        true,
                                        format!("Auto-reconnecting {label} (attempt {attempt}/3)..."),
                                    );
                                    let opts = self.options.clone();
                                    let _ = self.cmd_tx.send(WorkerCmd::Reconnect {
                                        serial,
                                        label,
                                        opts,
                                    });
                                }
                            }

                            if self.options.auto_mirror_on_launch && !self.auto_mirrored_once {
                                self.auto_mirrored_once = true;
                                let has_unmirrored_online =
                                    self.devices.iter().any(|d| d.online && !d.mirroring);
                                if has_unmirrored_online {
                                    let opts = self.options.clone();
                                    self.send(WorkerCmd::StartAll { opts, force: false });
                                }
                            }
                        }
                        Err(err) => {
                            self.last_error = Some(err);
                        }
                    }
                }
                WorkerEvent::Toast { ok, message } => {
                    self.set_toast(ok, message);
                }
                WorkerEvent::PackagesLoaded(pkgs) => {
                    self.installed_packages = pkgs;
                }
                WorkerEvent::OpenAppDetected {
                    auto_idx,
                    step_idx,
                    package,
                } => {
                    if let Some(auto) = self.automations.get_mut(auto_idx) {
                        if let Some(AutomationStep::LaunchApp { package: slot }) =
                            auto.steps.get_mut(step_idx)
                        {
                            *slot = package;
                            self.persist_automations();
                        }
                    }
                }
                WorkerEvent::AutomationProgress {
                    loop_index,
                    step_index,
                    summary,
                    completed_report,
                } => {
                    self.auto_active_step = Some((loop_index, step_index, summary));
                    if let Some(rep) = completed_report {
                        self.auto_run_logs.push(rep);
                    }
                }
                WorkerEvent::AutomationFinished {
                    name,
                    cancelled,
                    steps_executed,
                } => {
                    self.auto_running = false;
                    self.auto_active_step = None;
                    let msg = if cancelled {
                        format!("Stopped '{name}' after {steps_executed} step(s)")
                    } else {
                        format!("Completed '{name}' ({steps_executed} step(s))")
                    };
                    self.set_toast(!cancelled, msg);
                }
            }
        }
    }

    fn persist_automations(&self) {
        let _ = save_automations(&self.automations);
    }

    fn selected_automation_targets(&self) -> Vec<String> {
        let excluded = self
            .automations
            .get(self.selected_auto_idx)
            .map(|a| a.excluded_serials.as_slice())
            .unwrap_or(&[]);
        self.devices
            .iter()
            .filter(|d| d.online && !excluded.contains(&d.serial))
            .map(|d| d.serial.clone())
            .collect()
    }

    fn start_selected_automation(&mut self, ctx: &egui::Context) {
        if self.auto_running {
            return;
        }
        let serials = self.selected_automation_targets();
        if serials.is_empty() {
            self.set_toast(false, "Select at least one online device in 'Run On' first.");
            return;
        }
        let Some(auto) = self.automations.get(self.selected_auto_idx).cloned() else {
            return;
        };
        if auto.steps.is_empty() {
            self.set_toast(false, "Add at least one step (or Record actions) first.");
            return;
        }

        self.auto_running = true;
        self.auto_run_logs.clear();
        self.auto_active_step = None;
        self.auto_cancel = Arc::new(AtomicBool::new(false));

        let cancel = self.auto_cancel.clone();
        let evt_tx = self.evt_tx.clone();
        let ctx_clone = ctx.clone();

        thread::spawn(move || {
            let report = run_automation(&auto, &serials, None, &cancel, |loop_i, step_i, summary, done| {
                let _ = evt_tx.send(WorkerEvent::AutomationProgress {
                    loop_index: loop_i,
                    step_index: step_i,
                    summary: summary.to_string(),
                    completed_report: done.cloned(),
                });
                ctx_clone.request_repaint();
            });
            let _ = evt_tx.send(WorkerEvent::AutomationFinished {
                name: report.automation_name,
                cancelled: report.cancelled,
                steps_executed: report.steps_executed,
            });
            ctx_clone.request_repaint();
        });
    }
}

impl eframe::App for MirrorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events();

        // Live Macro Recorder: append newly recorded actions from mirrored phone windows in real time
        if self.sync_ctrl.is_recording() {
            let new_steps = self.sync_ctrl.drain_recorded_steps();
            if !new_steps.is_empty() {
                if let Some(auto) = self.automations.get_mut(self.selected_auto_idx) {
                    auto.steps.extend(new_steps);
                }
                self.persist_automations();
            }
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        if self.last_poll.elapsed() >= Duration::from_secs(2) {
            self.last_poll = Instant::now();
            self.agent_paused = is_agent_paused();
            let _ = self.cmd_tx.send(WorkerCmd::Refresh);
        }

        // Handle drag-and-drop APK install or file push onto the ADB Mirror window
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            let targets = self.synced_online_serials();
            if targets.is_empty() {
                self.set_toast(false, "Connect at least one online device before dropping files.");
            } else {
                for path in dropped {
                    let is_apk = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("apk"))
                        .unwrap_or(false);
                    if is_apk {
                        self.set_toast(
                            true,
                            format!("Installing APK on {} device(s)...", targets.len()),
                        );
                        self.send(WorkerCmd::BatchInstallApk {
                            serials: targets.clone(),
                            path,
                        });
                    } else {
                        self.set_toast(
                            true,
                            format!("Pushing file to {} device(s)...", targets.len()),
                        );
                        self.send(WorkerCmd::BatchPushFile {
                            serials: targets.clone(),
                            path,
                        });
                    }
                }
            }
        }

        // Interval scheduler for scheduled automations (runs automatically while ADB Mirror is open)
        if !self.auto_running && !self.sync_ctrl.is_recording() {
            let due_idx = self.automations.iter().enumerate().find_map(|(idx, a)| {
                if a.schedule_mins == 0 || a.steps.is_empty() {
                    return None;
                }
                let interval = Duration::from_secs(a.schedule_mins as u64 * 60);
                let elapsed_ok = self
                    .schedule_last_run
                    .get(&a.id)
                    .map(|t| t.elapsed() >= interval)
                    .unwrap_or(false);
                if elapsed_ok { Some(idx) } else { None }
            });
            if let Some(idx) = due_idx {
                let id = self.automations[idx].id.clone();
                self.schedule_last_run.insert(id, Instant::now());
                self.selected_auto_idx = idx;
                self.start_selected_automation(ctx);
            }
        }

        ctx.request_repaint_after(Duration::from_millis(600));

        if let Some(ref t) = self.toast {
            if t.ok && t.created.elapsed() >= Duration::from_secs(6) {
                self.toast = None;
            }
        }

        let online_count = self.devices.iter().filter(|d| d.online).count();
        let mirroring_count = self.devices.iter().filter(|d| d.mirroring).count();
        let synced_mirrored_count = self
            .devices
            .iter()
            .filter(|d| d.online && d.mirroring && !self.sync_excluded.contains(&d.serial))
            .count();
        let sync_on = self.sync_ctrl.is_enabled();

        // Top Header Bar
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(20, 23, 30))
                    .inner_margin(egui::Margin::symmetric(16, 11)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("ADB Mirror")
                                    .size(18.5)
                                    .strong()
                                    .color(egui::Color32::from_rgb(241, 245, 249)),
                            );
                            ui.add_space(6.0);
                            let dev_tab_fill = if self.active_tab == ActiveTab::Devices {
                                egui::Color32::from_rgb(37, 99, 235)
                            } else {
                                egui::Color32::from_rgb(35, 42, 56)
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(format!("Devices ({online_count})"))
                                            .size(11.5)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(dev_tab_fill)
                                    .corner_radius(6.0),
                                )
                                .clicked()
                            {
                                self.active_tab = ActiveTab::Devices;
                            }

                            let auto_tab_fill = if self.active_tab == ActiveTab::Automations {
                                egui::Color32::from_rgb(124, 58, 237)
                            } else {
                                egui::Color32::from_rgb(35, 42, 56)
                            };
                            let auto_label = if self.auto_running {
                                "Automations ●".to_string()
                            } else {
                                format!("Automations ({})", self.automations.len())
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(auto_label)
                                            .size(11.5)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(auto_tab_fill)
                                    .corner_radius(6.0),
                                )
                                .clicked()
                            {
                                self.active_tab = ActiveTab::Automations;
                            }
                        });
                        ui.label(
                            egui::RichText::new(format!(
                                "{online_count} online  ·  {mirroring_count} mirroring"
                            ))
                            .size(11.5)
                            .color(egui::Color32::from_rgb(148, 163, 184)),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("?").size(12.0).strong())
                                    .corner_radius(6.0),
                            )
                            .on_hover_text("Toggle quick scrcpy keyboard & mouse shortcuts")
                            .clicked()
                        {
                            self.show_shortcuts = !self.show_shortcuts;
                        }

                        let gear_label = if self.show_settings {
                            "Options ▲"
                        } else {
                            "Options ▼"
                        };
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new(gear_label).size(12.0))
                                    .corner_radius(6.0),
                            )
                            .clicked()
                        {
                            self.show_settings = !self.show_settings;
                        }

                        if mirroring_count > 1
                            && ui
                                .add(
                                    egui::Button::new(egui::RichText::new("Tile").size(12.0))
                                        .corner_radius(6.0),
                                )
                                .on_hover_text("Arrange all mirrored phone windows neatly side-by-side")
                                .clicked()
                        {
                            match tile_mirror_windows() {
                                Ok(n) => self.set_toast(true, format!("Tiled {n} mirrored window(s)")),
                                Err(e) => self.set_toast(false, e),
                            }
                        }

                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Shots").size(12.0))
                                    .corner_radius(6.0),
                            )
                            .on_hover_text("Open Pictures\\ADB Mirror in File Explorer")
                            .clicked()
                        {
                            match open_screenshots_folder() {
                                Ok(p) => self.set_toast(true, format!("Opened {}", p.display())),
                                Err(e) => self.set_toast(false, e),
                            }
                        }

                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Refresh").size(12.0))
                                    .corner_radius(6.0),
                            )
                            .clicked()
                        {
                            self.send(WorkerCmd::Refresh);
                        }

                        if mirroring_count > 0 {
                            let stop_btn = egui::Button::new(
                                egui::RichText::new("Stop All")
                                    .size(12.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(egui::Color32::from_rgb(190, 48, 60))
                            .corner_radius(6.0);
                            if ui.add(stop_btn).clicked() {
                                self.send(WorkerCmd::StopAll);
                            }
                        }

                        let mirror_all_btn = egui::Button::new(
                            egui::RichText::new("Mirror All")
                                .size(12.0)
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(if online_count > 0 {
                            egui::Color32::from_rgb(16, 152, 108)
                        } else {
                            egui::Color32::from_rgb(51, 65, 85)
                        })
                        .corner_radius(6.0);
                        if ui
                            .add_enabled(online_count > 0 && self.scrcpy_ready, mirror_all_btn)
                            .clicked()
                        {
                            let opts = self.options.clone();
                            self.send(WorkerCmd::StartAll { opts, force: false });
                        }
                    });
                });
            });

        // Bottom Bar: Wireless Connect + Pair + Saved Hosts + Toast
        egui::TopBottomPanel::bottom("footer")
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(20, 23, 30))
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                // Saved Wi-Fi Hosts quick-reconnect pills
                if !self.options.saved_wifi_hosts.is_empty() {
                    let saved = self.options.saved_wifi_hosts.clone();
                    let mut reconnect_host: Option<String> = None;
                    let mut remove_host: Option<String> = None;

                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("Saved Wi-Fi:")
                                .size(11.0)
                                .color(egui::Color32::from_rgb(148, 163, 184)),
                        );
                        for host in &saved {
                            let label = self
                                .options
                                .device_aliases
                                .get(host)
                                .map(|a| format!("{a} ({host})"))
                                .unwrap_or_else(|| host.clone());
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new(&label).size(11.0))
                                        .corner_radius(4.0),
                                )
                                .on_hover_text("Click to reconnect via Wi-Fi ADB")
                                .clicked()
                            {
                                reconnect_host = Some(host.clone());
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("x")
                                            .size(10.0)
                                            .color(egui::Color32::from_rgb(148, 163, 184)),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Forget saved host")
                                .clicked()
                            {
                                remove_host = Some(host.clone());
                            }
                        }
                    });

                    if let Some(h) = reconnect_host {
                        self.send(WorkerCmd::Connect(h));
                    }
                    if let Some(h) = remove_host {
                        forget_wifi_host(&h);
                        self.options.saved_wifi_hosts.retain(|x| x != &h);
                    }
                    ui.add_space(5.0);
                }

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Wi-Fi ADB:")
                            .size(12.0)
                            .color(egui::Color32::from_rgb(148, 163, 184)),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.wifi_input)
                            .hint_text("192.168.1.50:5555")
                            .desired_width((ui.available_width() - 146.0).max(120.0)),
                    );
                    let enter_pressed =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let connect_clicked = ui
                        .add(
                            egui::Button::new(egui::RichText::new("Connect").size(12.0))
                                .fill(egui::Color32::from_rgb(37, 99, 235))
                                .corner_radius(6.0),
                        )
                        .clicked();

                    if (enter_pressed || connect_clicked) && !self.wifi_input.trim().is_empty() {
                        let addr = self.wifi_input.trim().to_string();
                        self.send(WorkerCmd::Connect(addr));
                    }

                    let pair_lbl = if self.show_pair_bar { "Pair ▲" } else { "Pair" };
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new(pair_lbl).size(12.0))
                                .corner_radius(6.0),
                        )
                        .on_hover_text("Android 11+ Wireless Debugging pairing (IP:port + 6-digit code)")
                        .clicked()
                    {
                        self.show_pair_bar = !self.show_pair_bar;
                    }
                });

                if self.show_pair_bar {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Pair:")
                                .size(11.5)
                                .color(egui::Color32::from_rgb(148, 163, 184)),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.pair_addr_input)
                                .hint_text("IP:pair_port")
                                .desired_width(165.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.pair_code_input)
                                .hint_text("6-digit code")
                                .desired_width(105.0),
                        );
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Pair Now").size(12.0))
                                    .fill(egui::Color32::from_rgb(124, 58, 237))
                                    .corner_radius(6.0),
                            )
                            .clicked()
                        {
                            let address = self.pair_addr_input.trim().to_string();
                            let code = self.pair_code_input.trim().to_string();
                            self.send(WorkerCmd::Pair { address, code });
                        }
                    });
                }

                if let Some(ref toast) = self.toast {
                    ui.add_space(6.0);
                    let (bg, fg) = if toast.ok {
                        (
                            egui::Color32::from_rgb(18, 54, 42),
                            egui::Color32::from_rgb(134, 239, 172),
                        )
                    } else {
                        (
                            egui::Color32::from_rgb(69, 24, 30),
                            egui::Color32::from_rgb(252, 165, 165),
                        )
                    };
                    egui::Frame::NONE
                        .fill(bg)
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(egui::RichText::new(&toast.message).size(12.0).color(fg));
                        });
                }
            });

        // Main Body
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(15, 17, 23))
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                if self.active_tab == ActiveTab::Automations {
                    self.render_automations_tab(ui, ctx);
                    return;
                }
                // Missing tool warnings with 1-click guided WinGet installer
                if !self.adb_ready || !self.scrcpy_ready {
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(69, 24, 30))
                        .corner_radius(8.0)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let msg = if !self.adb_ready {
                                    "adb.exe not found. Install Android Platform Tools."
                                } else {
                                    "scrcpy.exe not found. Install scrcpy to mirror screens."
                                };
                                ui.label(
                                    egui::RichText::new(msg)
                                        .color(egui::Color32::from_rgb(252, 165, 165))
                                        .size(12.5),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("Install via WinGet")
                                                        .size(11.5)
                                                        .strong()
                                                        .color(egui::Color32::WHITE),
                                                )
                                                .fill(egui::Color32::from_rgb(37, 99, 235))
                                                .corner_radius(5.0),
                                            )
                                            .clicked()
                                        {
                                            match launch_winget_prereq_install() {
                                                Ok(()) => self.set_toast(
                                                    true,
                                                    "Opened WinGet installer — restart ADB Mirror once finished.",
                                                ),
                                                Err(e) => self.set_toast(false, e),
                                            }
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(8.0);
                }

                // Multi-Device Sync Control Bar
                let sync_bg = if sync_on {
                    egui::Color32::from_rgb(32, 26, 58)
                } else {
                    egui::Color32::from_rgb(22, 26, 36)
                };
                let sync_border = if sync_on {
                    egui::Color32::from_rgb(139, 92, 246)
                } else {
                    egui::Color32::from_rgb(44, 52, 68)
                };

                egui::Frame::NONE
                    .fill(sync_bg)
                    .stroke(egui::Stroke::new(1.0_f32, sync_border))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let toggle_text = if sync_on {
                                format!(
                                    "Sync Control: ON ({synced_mirrored_count} mirrored · {} actions)",
                                    self.sync_ctrl.synced_action_count()
                                )
                            } else {
                                "Sync Control: OFF".to_string()
                            };
                            let toggle_fill = if sync_on {
                                egui::Color32::from_rgb(124, 58, 237)
                            } else {
                                egui::Color32::from_rgb(45, 55, 72)
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(toggle_text)
                                            .size(12.0)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(toggle_fill)
                                    .corner_radius(6.0),
                                )
                                .on_hover_text(
                                    "When ON, clicks, swipes, scrolls, and typing inside ANY synced scrcpy window replicate to all other synced devices",
                                )
                                .clicked()
                            {
                                let next = !sync_on;
                                self.push_sync_targets();
                                self.sync_ctrl.set_enabled(next);
                                if next {
                                    self.set_toast(
                                        true,
                                        format!(
                                            "Sync Control ON — click/swipe inside any mirrored window to control {synced_mirrored_count} synced device(s)"
                                        ),
                                    );
                                } else {
                                    self.set_toast(true, "Sync Control OFF");
                                }
                            }

                            // Quick 1-click broadcast buttons + Human Takeover (Pause AI Agents)
                            let targets = self.synced_online_serials();
                            let agent_lbl = if self.agent_paused {
                                "Agents: PAUSED"
                            } else {
                                "Pause Agents"
                            };
                            let agent_fill = if self.agent_paused {
                                egui::Color32::from_rgb(217, 119, 6)
                            } else {
                                egui::Color32::from_rgb(45, 55, 72)
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(agent_lbl)
                                            .size(11.0)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(agent_fill)
                                    .corner_radius(5.0),
                                )
                                .on_hover_text(
                                    "Human Takeover: pause/resume MCP AI agent mutating actions while you use the phones",
                                )
                                .clicked()
                            {
                                let next = !self.agent_paused;
                                if set_agent_paused(next, Some("GUI Human Takeover")).is_ok() {
                                    self.agent_paused = next;
                                    self.set_toast(
                                        true,
                                        if next {
                                            "AI agents paused (Human Takeover active)"
                                        } else {
                                            "AI agents resumed"
                                        },
                                    );
                                }
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add_enabled(
                                            !targets.is_empty(),
                                            egui::Button::new(
                                                egui::RichText::new("Unlock")
                                                    .size(11.0)
                                                    .strong()
                                                    .color(egui::Color32::WHITE),
                                            )
                                            .fill(egui::Color32::from_rgb(16, 152, 108))
                                            .corner_radius(5.0),
                                        )
                                        .on_hover_text(
                                            "Wake, swipe up, and unlock all checked devices using each device's saved Note/PIN",
                                        )
                                        .clicked()
                                    {
                                        self.send(WorkerCmd::BroadcastUnlock(targets.clone()));
                                    }
                                    for (lbl, keycode) in [
                                        ("Wake", "KEYCODE_WAKEUP"),
                                        ("Recents", "KEYCODE_APP_SWITCH"),
                                        ("Home", "KEYCODE_HOME"),
                                        ("Back", "KEYCODE_BACK"),
                                    ] {
                                        if ui
                                            .add_enabled(
                                                !targets.is_empty(),
                                                egui::Button::new(
                                                    egui::RichText::new(lbl).size(11.0),
                                                )
                                                .corner_radius(5.0),
                                            )
                                            .on_hover_text(format!(
                                                "Send {lbl} to all {} checked online device(s)",
                                                targets.len()
                                            ))
                                            .clicked()
                                        {
                                            self.send(WorkerCmd::BroadcastKey {
                                                serials: targets.clone(),
                                                keycode: keycode.to_string(),
                                            });
                                        }
                                    }
                                },
                            );
                        });

                        // Second row inside Sync Bar: Size-independent Tap-by-Text + Safe Scroll/Page buttons
                        let sync_targets = self.synced_online_serials();
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Tap Text:")
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(148, 163, 184)),
                            );
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.tap_text_input)
                                    .hint_text("Button/app name (works on any size)")
                                    .desired_width(185.0),
                            );
                            let enter = resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let tap_btn = ui
                                .add_enabled(
                                    !sync_targets.is_empty() && !self.tap_text_input.trim().is_empty(),
                                    egui::Button::new(egui::RichText::new("Tap All").size(11.0))
                                        .fill(egui::Color32::from_rgb(16, 152, 108))
                                        .corner_radius(5.0),
                                )
                                .on_hover_text(
                                    "Finds this exact label via UI tree on each phone separately and taps its center (size/model independent)",
                                );
                            if (tap_btn.clicked() || enter)
                                && !sync_targets.is_empty()
                                && !self.tap_text_input.trim().is_empty()
                            {
                                let q = self.tap_text_input.trim().to_string();
                                self.send(WorkerCmd::BroadcastClickText {
                                    serials: sync_targets.clone(),
                                    query: q,
                                });
                            }

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    for (lbl, dir, tip) in [
                                        ("Pg →", "left", "Flip to next page (right-to-left swipe)"),
                                        ("Pg ←", "right", "Flip to previous page (left-to-right swipe)"),
                                        ("Scroll ↓", "up", "Scroll down feed (snappy safe-zone swipe)"),
                                        ("Scroll ↑", "down", "Scroll up feed (snappy safe-zone swipe)"),
                                    ] {
                                        if ui
                                            .add_enabled(
                                                !sync_targets.is_empty(),
                                                egui::Button::new(
                                                    egui::RichText::new(lbl).size(10.5),
                                                )
                                                .corner_radius(5.0),
                                            )
                                            .on_hover_text(tip)
                                            .clicked()
                                        {
                                            self.send(WorkerCmd::BroadcastScroll {
                                                serials: sync_targets.clone(),
                                                direction: dir.to_string(),
                                            });
                                        }
                                    }
                                },
                            );
                        });

                        if sync_on {
                            ui.add_space(4.0);
                            let hint = if synced_mirrored_count < 2 {
                                "Mirror at least 2 checked devices to broadcast clicks/swipes/keys between their windows."
                            } else {
                                "Active: click, drag/swipe, right-click (Back), middle-click (Home), scroll, or type in ANY synced scrcpy window."
                            };
                            ui.label(
                                egui::RichText::new(hint)
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(196, 181, 253)),
                            );
                        }
                    });
                ui.add_space(8.0);

                // Quick Shortcuts Cheatsheet Drawer
                if self.show_shortcuts {
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(24, 28, 38))
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            egui::Color32::from_rgb(44, 52, 68),
                        ))
                        .corner_radius(8.0)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new("Mirrored Window Shortcuts (scrcpy)")
                                    .size(12.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(203, 213, 225)),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "Right-click = Back  ·  Middle-click = Home  ·  Alt+O = Phone screen off  ·  Alt+F = Fullscreen\nAlt+P = Power  ·  Alt+S = Recents  ·  Ctrl+V = Paste  ·  Drag & drop APK/file to install/transfer",
                                )
                                .size(11.0)
                                .color(egui::Color32::from_rgb(148, 163, 184)),
                            );
                        });
                    ui.add_space(8.0);
                }

                // Collapsible Settings Panel
                if self.show_settings {
                    let mut changed = false;
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(24, 28, 38))
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            egui::Color32::from_rgb(44, 52, 68),
                        ))
                        .corner_radius(8.0)
                        .inner_margin(12.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Mirror Options (applied to new sessions)")
                                        .size(12.0)
                                        .strong()
                                        .color(egui::Color32::from_rgb(203, 213, 225)),
                                );
                                if mirroring_count > 0 {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        egui::RichText::new("Apply & Restart Mirrors")
                                                            .size(11.0)
                                                            .strong()
                                                            .color(egui::Color32::WHITE),
                                                    )
                                                    .fill(egui::Color32::from_rgb(37, 99, 235))
                                                    .corner_radius(5.0),
                                                )
                                                .on_hover_text(
                                                    "Restart all active mirror windows using these options",
                                                )
                                                .clicked()
                                            {
                                                let opts = self.options.clone();
                                                self.send(WorkerCmd::StartAll { opts, force: true });
                                            }
                                        },
                                    );
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                changed |= ui
                                    .checkbox(&mut self.options.stay_awake, "Stay awake")
                                    .changed();
                                changed |= ui
                                    .checkbox(&mut self.options.always_on_top, "Always on top")
                                    .changed();
                                changed |= ui
                                    .checkbox(&mut self.options.turn_screen_off, "Turn screen off")
                                    .changed();
                                changed |= ui
                                    .checkbox(&mut self.options.no_audio, "Mute audio")
                                    .changed();
                                changed |= ui
                                    .checkbox(&mut self.options.borderless, "Borderless")
                                    .changed();
                                changed |= ui
                                    .checkbox(&mut self.options.keyboard_uhid, "HID keyboard")
                                    .on_hover_text(
                                        "Uses --keyboard=uhid (virtual physical keyboard). After restarting the mirror, click the phone window and type directly on your PC keyboard (Space/Enter opens PIN prompt, type PIN/password + Enter to unlock even on a black lockscreen).",
                                    )
                                    .changed();
                                changed |= ui
                                    .checkbox(
                                        &mut self.options.wifi_optimize,
                                        "Wi-Fi optimize (1024px · 4M)",
                                    )
                                    .on_hover_text(
                                        "Automatically caps Wi-Fi streams to 1024px, 4 Mbps, no audio for low latency",
                                    )
                                    .changed();
                                changed |= ui
                                    .checkbox(
                                        &mut self.options.auto_reconnect,
                                        "Auto-reconnect on disconnect",
                                    )
                                    .on_hover_text(
                                        "Automatically re-opens mirrors dropped by Xiaomi HyperOS lockscreen unlock or brief Wi-Fi drops (manual window closes stay closed)",
                                    )
                                    .changed();
                                changed |= ui
                                    .checkbox(
                                        &mut self.options.auto_mirror_on_launch,
                                        "Auto-mirror on launch",
                                    )
                                    .changed();
                            });

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Max size:").size(12.0));
                                let current_size = self.options.max_size.unwrap_or(0);
                                let size_label = match current_size {
                                    0 => "Native",
                                    1280 => "1280px",
                                    1024 => "1024px",
                                    800 => "800px",
                                    _ => "Custom",
                                };
                                egui::ComboBox::from_id_salt("max_size_combo")
                                    .selected_text(size_label)
                                    .width(86.0)
                                    .show_ui(ui, |ui| {
                                        for (val, lbl) in [
                                            (None, "Native"),
                                            (Some(1280), "1280px"),
                                            (Some(1024), "1024px"),
                                            (Some(800), "800px"),
                                        ] {
                                            if ui
                                                .selectable_value(
                                                    &mut self.options.max_size,
                                                    val,
                                                    lbl,
                                                )
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        }
                                    });

                                ui.add_space(12.0);
                                ui.label(egui::RichText::new("FPS:").size(12.0));
                                let current_fps = self.options.max_fps.unwrap_or(0);
                                let fps_label = match current_fps {
                                    0 => "Default",
                                    60 => "60 fps",
                                    30 => "30 fps",
                                    _ => "Custom",
                                };
                                egui::ComboBox::from_id_salt("max_fps_combo")
                                    .selected_text(fps_label)
                                    .width(82.0)
                                    .show_ui(ui, |ui| {
                                        for (val, lbl) in [
                                            (None, "Default"),
                                            (Some(60), "60 fps"),
                                            (Some(30), "30 fps"),
                                        ] {
                                            if ui
                                                .selectable_value(
                                                    &mut self.options.max_fps,
                                                    val,
                                                    lbl,
                                                )
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        }
                                    });
                            });
                        });
                    if changed {
                        self.persist_options();
                    }
                    ui.add_space(8.0);
                }

                if let Some(ref err) = self.last_error {
                    ui.label(
                        egui::RichText::new(format!("ADB Error: {err}"))
                            .color(egui::Color32::from_rgb(252, 165, 165))
                            .size(12.5),
                    );
                    ui.add_space(8.0);
                }

                // Device List
                if self.devices.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(64.0);
                        ui.label(
                            egui::RichText::new("No ADB devices detected")
                                .size(16.0)
                                .strong()
                                .color(egui::Color32::from_rgb(203, 213, 225)),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "Connect an Android device via USB with USB Debugging enabled,\nor enter an IP:port below for wireless ADB.",
                            )
                            .size(12.5)
                            .color(egui::Color32::from_rgb(148, 163, 184)),
                        );
                        ui.add_space(12.0);
                        ui.label(
                            egui::RichText::new("Auto-refreshing every 2s...")
                                .size(11.5)
                                .color(egui::Color32::from_rgb(100, 116, 139)),
                        );
                    });
                } else {
                    let devices_snapshot = self.devices.clone();
                    let mut pending_cmd: Option<WorkerCmd> = None;
                    let mut start_edit: Option<(String, String)> = None;
                    let mut commit_edit: Option<(String, String)> = None;
                    let mut cancel_edit = false;
                    let mut start_note_edit: Option<(String, String)> = None;
                    let mut commit_note_edit: Option<(String, String)> = None;
                    let mut cancel_note_edit = false;
                    let mut copy_note_val: Option<(String, String)> = None;
                    let mut sync_membership_changed = false;

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for dev in &devices_snapshot {
                            let is_editing =
                                self.editing_serial.as_deref() == Some(dev.serial.as_str());
                            let mut included_in_sync = !self.sync_excluded.contains(&dev.serial);

                            let border_color = if dev.mirroring && sync_on && included_in_sync {
                                egui::Color32::from_rgb(139, 92, 246)
                            } else if dev.mirroring {
                                egui::Color32::from_rgb(16, 185, 129)
                            } else if dev.online {
                                egui::Color32::from_rgb(48, 58, 78)
                            } else {
                                egui::Color32::from_rgb(66, 52, 42)
                            };

                            egui::Frame::NONE
                                .fill(egui::Color32::from_rgb(24, 28, 38))
                                .stroke(egui::Stroke::new(1.0_f32, border_color))
                                .corner_radius(10.0)
                                .inner_margin(12.0)
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        // Left: sync checkbox + info
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .checkbox(&mut included_in_sync, "")
                                                    .on_hover_text("Include this device in Sync Control & broadcast keys")
                                                    .changed()
                                                {
                                                    if included_in_sync {
                                                        self.sync_excluded.remove(&dev.serial);
                                                    } else {
                                                        self.sync_excluded.insert(dev.serial.clone());
                                                    }
                                                    sync_membership_changed = true;
                                                }

                                                let (dot_color, status_text) = if dev.mirroring {
                                                    (egui::Color32::from_rgb(34, 197, 94), "MIRRORING")
                                                } else if dev.online {
                                                    (egui::Color32::from_rgb(56, 189, 248), "ONLINE")
                                                } else if dev.state == "unauthorized" {
                                                    (egui::Color32::from_rgb(245, 158, 11), "UNAUTHORIZED")
                                                } else {
                                                    (egui::Color32::from_rgb(148, 163, 184), "OFFLINE")
                                                };

                                                let (rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(9.0, 9.0),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter()
                                                    .circle_filled(rect.center(), 4.5, dot_color);

                                                if is_editing {
                                                    let resp = ui.add(
                                                        egui::TextEdit::singleline(&mut self.editing_name)
                                                            .hint_text("Custom phone name...")
                                                            .desired_width(155.0),
                                                    );
                                                    let enter = resp.lost_focus()
                                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                                                    if ui.small_button("Save").clicked() || enter {
                                                        commit_edit = Some((
                                                            dev.serial.clone(),
                                                            self.editing_name.clone(),
                                                        ));
                                                    }
                                                    if ui.small_button("Cancel").clicked() || esc {
                                                        cancel_edit = true;
                                                    }
                                                } else {
                                                    ui.label(
                                                        egui::RichText::new(dev.display_name())
                                                            .size(14.5)
                                                            .strong()
                                                            .color(egui::Color32::from_rgb(241, 245, 249)),
                                                    );
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                egui::RichText::new("Rename")
                                                                    .size(10.5)
                                                                    .color(egui::Color32::from_rgb(148, 163, 184)),
                                                            )
                                                            .corner_radius(4.0),
                                                        )
                                                        .on_hover_text("Edit custom nickname for this phone")
                                                        .clicked()
                                                    {
                                                        start_edit = Some((
                                                            dev.serial.clone(),
                                                            dev.alias
                                                                .clone()
                                                                .unwrap_or_else(|| dev.display_name()),
                                                        ));
                                                    }
                                                    badge(ui, status_text, dot_color);
                                                }
                                            });

                                            ui.add_space(4.0);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&dev.serial)
                                                        .monospace()
                                                        .size(11.0)
                                                        .color(egui::Color32::from_rgb(148, 163, 184)),
                                                );
                                                if dev.alias.is_some() {
                                                    if let Some(ref m) = dev.model {
                                                        ui.label(
                                                            egui::RichText::new(format!("({m})"))
                                                                .size(11.0)
                                                                .color(egui::Color32::from_rgb(100, 116, 139)),
                                                        );
                                                    }
                                                }
                                                badge(
                                                    ui,
                                                    dev.transport.label(),
                                                    egui::Color32::from_rgb(129, 140, 248),
                                                );
                                                if let Some(ref ver) = dev.android_version {
                                                    badge(
                                                        ui,
                                                        &format!("Android {ver}"),
                                                        egui::Color32::from_rgb(148, 163, 184),
                                                    );
                                                }
                                                if let Some(bat) = dev.battery_level {
                                                    let bat_color = if dev.battery_charging {
                                                        egui::Color32::from_rgb(56, 189, 248)
                                                    } else if bat <= 20 {
                                                        egui::Color32::from_rgb(248, 113, 113)
                                                    } else if bat <= 45 {
                                                        egui::Color32::from_rgb(251, 191, 36)
                                                    } else {
                                                        egui::Color32::from_rgb(74, 222, 128)
                                                    };
                                                    let bat_lbl = if dev.battery_charging {
                                                        format!("{bat}% +")
                                                    } else {
                                                        format!("{bat}%")
                                                    };
                                                    badge(ui, &bat_lbl, bat_color);
                                                }
                                                if let Some((w, h)) = dev.screen_size {
                                                    ui.label(
                                                        egui::RichText::new(format!("{w}x{h}"))
                                                            .size(10.5)
                                                            .color(egui::Color32::from_rgb(100, 116, 139)),
                                                    );
                                                }
                                                if let Some(pid) = dev.mirror_pid {
                                                    ui.label(
                                                        egui::RichText::new(format!("PID {pid}"))
                                                            .size(10.5)
                                                            .color(egui::Color32::from_rgb(100, 116, 139)),
                                                    );
                                                }
                                            });

                                            if dev.state == "unauthorized" {
                                                ui.add_space(3.0);
                                                ui.label(
                                                    egui::RichText::new(
                                                        "Tap 'Allow USB debugging' on the phone screen.",
                                                    )
                                                    .size(11.5)
                                                    .color(egui::Color32::from_rgb(251, 191, 36)),
                                                );
                                            }

                                            // Per-device masked Note / PIN row
                                            ui.add_space(4.0);
                                            let is_editing_note = self.editing_note_serial.as_deref()
                                                == Some(dev.serial.as_str());
                                            let saved_note =
                                                self.options.device_notes.get(&dev.serial).cloned();
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new("Note:")
                                                        .size(11.0)
                                                        .color(egui::Color32::from_rgb(148, 163, 184)),
                                                );
                                                if is_editing_note {
                                                    let resp = ui.add(
                                                        egui::TextEdit::singleline(
                                                            &mut self.editing_note_text,
                                                        )
                                                        .hint_text("PIN, password, or label...")
                                                        .desired_width(150.0),
                                                    );
                                                    let enter = resp.lost_focus()
                                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                                    let esc = ui
                                                        .input(|i| i.key_pressed(egui::Key::Escape));
                                                    if ui.small_button("Save").clicked() || enter {
                                                        commit_note_edit = Some((
                                                            dev.serial.clone(),
                                                            self.editing_note_text.clone(),
                                                        ));
                                                    }
                                                    if ui.small_button("Cancel").clicked() || esc {
                                                        cancel_note_edit = true;
                                                    }
                                                } else if let Some(ref note_val) = saved_note {
                                                    let revealed =
                                                        self.revealed_notes.contains(&dev.serial);
                                                    let display_str = if revealed {
                                                        note_val.clone()
                                                    } else {
                                                        "*".repeat(note_val.chars().count().clamp(4, 12))
                                                    };
                                                    ui.label(
                                                        egui::RichText::new(display_str)
                                                            .monospace()
                                                            .size(11.0)
                                                            .color(egui::Color32::from_rgb(226, 232, 240)),
                                                    );
                                                    let eye_lbl = if revealed { "Hide" } else { "Show" };
                                                    if ui.small_button(eye_lbl).clicked() {
                                                        if revealed {
                                                            self.revealed_notes.remove(&dev.serial);
                                                        } else {
                                                            self.revealed_notes
                                                                .insert(dev.serial.clone());
                                                        }
                                                    }
                                                    if ui
                                                        .small_button("Copy")
                                                        .on_hover_text("Copy note to clipboard")
                                                        .clicked()
                                                    {
                                                        copy_note_val = Some((
                                                            dev.display_name(),
                                                            note_val.clone(),
                                                        ));
                                                    }
                                                    if ui.small_button("Edit").clicked() {
                                                        start_note_edit = Some((
                                                            dev.serial.clone(),
                                                            note_val.clone(),
                                                        ));
                                                    }
                                                } else if ui
                                                    .add(
                                                        egui::Button::new(
                                                            egui::RichText::new("+ Add note / PIN")
                                                                .size(10.5)
                                                                .color(egui::Color32::from_rgb(148, 163, 184)),
                                                        )
                                                        .corner_radius(4.0),
                                                    )
                                                    .on_hover_text(
                                                        "Store a local note or lockscreen PIN (masked by default, saved locally only)",
                                                    )
                                                    .clicked()
                                                {
                                                    start_note_edit =
                                                        Some((dev.serial.clone(), String::new()));
                                                }
                                            });
                                        });

                                        // Right: action buttons
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if dev.mirroring {
                                                    let stop_btn = egui::Button::new(
                                                        egui::RichText::new("Stop")
                                                            .size(12.0)
                                                            .strong()
                                                            .color(egui::Color32::WHITE),
                                                    )
                                                    .fill(egui::Color32::from_rgb(190, 48, 60))
                                                    .min_size(egui::vec2(64.0, 30.0))
                                                    .corner_radius(7.0);
                                                    if ui.add(stop_btn).clicked() {
                                                        pending_cmd = Some(WorkerCmd::Stop(
                                                            dev.serial.clone(),
                                                        ));
                                                    }
                                                } else {
                                                    let start_btn = egui::Button::new(
                                                        egui::RichText::new("Mirror")
                                                            .size(12.0)
                                                            .strong()
                                                            .color(egui::Color32::WHITE),
                                                    )
                                                    .fill(if dev.online {
                                                        egui::Color32::from_rgb(16, 152, 108)
                                                    } else {
                                                        egui::Color32::from_rgb(51, 65, 85)
                                                    })
                                                    .min_size(egui::vec2(64.0, 30.0))
                                                    .corner_radius(7.0);
                                                    if ui
                                                        .add_enabled(
                                                            dev.online && self.scrcpy_ready,
                                                            start_btn,
                                                        )
                                                        .clicked()
                                                    {
                                                        pending_cmd = Some(WorkerCmd::Start {
                                                            serial: dev.serial.clone(),
                                                            label: dev.display_name(),
                                                            opts: self.options.clone(),
                                                        });
                                                    }
                                                }

                                                if dev.online {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                egui::RichText::new("Shot")
                                                                    .size(11.5),
                                                            )
                                                            .min_size(egui::vec2(42.0, 30.0))
                                                            .corner_radius(7.0),
                                                        )
                                                        .on_hover_text(
                                                            "Take PNG screenshot -> Pictures\\ADB Mirror",
                                                        )
                                                        .clicked()
                                                    {
                                                        pending_cmd = Some(WorkerCmd::Screenshot(
                                                            dev.serial.clone(),
                                                        ));
                                                    }

                                                    if dev.transport == Transport::Usb {
                                                        if ui
                                                            .add(
                                                                egui::Button::new(
                                                                    egui::RichText::new("Wi-Fi")
                                                                        .size(11.5),
                                                                )
                                                                .min_size(egui::vec2(44.0, 30.0))
                                                                .corner_radius(7.0),
                                                            )
                                                            .on_hover_text(
                                                                "Enable wireless ADB (tcpip 5555) and connect over Wi-Fi",
                                                            )
                                                            .clicked()
                                                        {
                                                            pending_cmd = Some(
                                                                WorkerCmd::EnableWireless(
                                                                    dev.serial.clone(),
                                                                ),
                                                            );
                                                        }
                                                    } else if dev.transport == Transport::Wifi
                                                        && ui
                                                            .add(
                                                                egui::Button::new(
                                                                    egui::RichText::new("Drop")
                                                                        .size(11.5),
                                                                )
                                                                .min_size(egui::vec2(42.0, 30.0))
                                                                .corner_radius(7.0),
                                                            )
                                                            .on_hover_text(
                                                                "Disconnect this Wi-Fi ADB device",
                                                            )
                                                            .clicked()
                                                    {
                                                        pending_cmd = Some(
                                                            WorkerCmd::Disconnect(
                                                                dev.serial.clone(),
                                                            ),
                                                        );
                                                    }
                                                }
                                            },
                                        );
                                    });
                                });

                            ui.add_space(8.0);
                        }
                    });

                    if sync_membership_changed {
                        self.push_sync_targets();
                    }
                    if let Some((serial, initial)) = start_edit {
                        self.editing_serial = Some(serial);
                        self.editing_name = initial;
                    }
                    if let Some((serial, new_name)) = commit_edit {
                        self.editing_serial = None;
                        match set_device_alias(&serial, Some(&new_name)) {
                            Ok(saved) => {
                                match &saved {
                                    Some(n) => {
                                        self.options
                                            .device_aliases
                                            .insert(serial.clone(), n.clone());
                                        self.set_toast(true, format!("Renamed {serial} -> {n}"));
                                    }
                                    None => {
                                        self.options.device_aliases.remove(&serial);
                                        self.set_toast(
                                            true,
                                            format!("Reset custom name for {serial}"),
                                        );
                                    }
                                }
                                if let Some(d) =
                                    self.devices.iter_mut().find(|d| d.serial == serial)
                                {
                                    d.alias = saved;
                                }
                            }
                            Err(e) => self.set_toast(false, e),
                        }
                    }
                    if cancel_edit {
                        self.editing_serial = None;
                    }
                    if let Some((serial, initial)) = start_note_edit {
                        self.editing_note_serial = Some(serial);
                        self.editing_note_text = initial;
                    }
                    if let Some((serial, new_note)) = commit_note_edit {
                        self.editing_note_serial = None;
                        match set_device_note(&serial, Some(&new_note)) {
                            Ok(saved) => {
                                match &saved {
                                    Some(n) => {
                                        self.options
                                            .device_notes
                                            .insert(serial.clone(), n.clone());
                                        self.set_toast(true, format!("Saved local note for {serial}"));
                                    }
                                    None => {
                                        self.options.device_notes.remove(&serial);
                                        self.revealed_notes.remove(&serial);
                                        self.set_toast(true, format!("Cleared note for {serial}"));
                                    }
                                }
                                if let Some(d) =
                                    self.devices.iter_mut().find(|d| d.serial == serial)
                                {
                                    d.has_note = saved.is_some();
                                }
                            }
                            Err(e) => self.set_toast(false, e),
                        }
                    }
                    if cancel_note_edit {
                        self.editing_note_serial = None;
                    }
                    if let Some((name, val)) = copy_note_val {
                        ctx.copy_text(val);
                        self.set_toast(true, format!("Copied note for {name} to clipboard"));
                    }
                    if let Some(cmd) = pending_cmd {
                        self.send(cmd);
                    }
                }
            });
    }
}

impl MirrorApp {
    fn render_automations_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let is_recording = self.sync_ctrl.is_recording();

        if self.automations.is_empty() {
            self.automations.push(Automation {
                id: format!("auto-{}", now_ms_id()),
                name: "My Automation".to_string(),
                description: String::new(),
                repeat: 1,
                schedule_mins: 0,
                excluded_serials: Vec::new(),
                steps: Vec::new(),
            });
            self.selected_auto_idx = 0;
            self.persist_automations();
        }
        if self.selected_auto_idx >= self.automations.len() {
            self.selected_auto_idx = self.automations.len() - 1;
        }
        let targets = self.selected_automation_targets();

        // Row 1: Automation selector + New / Duplicate / Delete
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Routine:")
                    .size(12.0)
                    .color(egui::Color32::from_rgb(148, 163, 184)),
            );
            let current_name = self.automations[self.selected_auto_idx].name.clone();
            egui::ComboBox::from_id_salt("automation_picker")
                .selected_text(current_name)
                .width(235.0)
                .show_ui(ui, |ui| {
                    for idx in 0..self.automations.len() {
                        let lbl = format!(
                            "{} ({} steps)",
                            self.automations[idx].name,
                            self.automations[idx].steps.len()
                        );
                        ui.selectable_value(&mut self.selected_auto_idx, idx, lbl);
                    }
                });

            if ui
                .add_enabled(!self.auto_running, egui::Button::new("+ New").corner_radius(5.0))
                .clicked()
            {
                let n = self.automations.len() + 1;
                self.automations.push(Automation {
                    id: format!("auto-{}", now_ms_id()),
                    name: format!("Custom Routine {n}"),
                    description: String::new(),
                    repeat: 1,
                    schedule_mins: 0,
                    excluded_serials: Vec::new(),
                    steps: Vec::new(),
                });
                self.selected_auto_idx = self.automations.len() - 1;
                self.persist_automations();
            }

            if ui
                .add_enabled(
                    !self.auto_running,
                    egui::Button::new("Duplicate").corner_radius(5.0),
                )
                .clicked()
            {
                let mut cloned = self.automations[self.selected_auto_idx].clone();
                cloned.id = format!("auto-{}", now_ms_id());
                cloned.name = format!("{} (Copy)", cloned.name);
                self.automations.push(cloned);
                self.selected_auto_idx = self.automations.len() - 1;
                self.persist_automations();
            }

            if ui
                .add_enabled(
                    !self.auto_running,
                    egui::Button::new("Export").corner_radius(5.0),
                )
                .on_hover_text("Copy this automation as shareable JSON to clipboard")
                .clicked()
            {
                if let Ok(json) = serde_json::to_string_pretty(&self.automations[self.selected_auto_idx]) {
                    ctx.copy_text(json);
                    self.set_toast(true, "Copied automation JSON to clipboard");
                }
            }

            if ui
                .add_enabled(
                    !self.auto_running,
                    egui::Button::new("Import").corner_radius(5.0),
                )
                .on_hover_text("Import a shared automation JSON")
                .clicked()
            {
                self.show_import_box = !self.show_import_box;
            }

            if self.automations.len() > 1
                && ui
                    .add_enabled(
                        !self.auto_running,
                        egui::Button::new(
                            egui::RichText::new("Delete")
                                .color(egui::Color32::from_rgb(252, 165, 165)),
                        )
                        .corner_radius(5.0),
                    )
                    .clicked()
            {
                self.automations.remove(self.selected_auto_idx);
                if self.selected_auto_idx >= self.automations.len() {
                    self.selected_auto_idx = self.automations.len() - 1;
                }
                self.persist_automations();
            }
        });

        ui.add_space(8.0);

        if self.show_import_box {
            egui::Frame::NONE
                .fill(egui::Color32::from_rgb(20, 24, 34))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgb(56, 189, 248),
                ))
                .corner_radius(7.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Paste Automation JSON:").size(11.5));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.import_json_text)
                                .hint_text("{\"id\":..., \"name\":..., \"steps\":[...]}")
                                .desired_width((ui.available_width() - 140.0).max(160.0)),
                        );
                        if ui.button("Import Now").clicked() {
                            match serde_json::from_str::<Automation>(self.import_json_text.trim()) {
                                Ok(mut parsed) => {
                                    parsed.id = format!("auto-{}", now_ms_id());
                                    let name = parsed.name.clone();
                                    if parsed.schedule_mins > 0 {
                                        self.schedule_last_run
                                            .insert(parsed.id.clone(), Instant::now());
                                    }
                                    self.automations.push(parsed);
                                    self.selected_auto_idx = self.automations.len() - 1;
                                    self.persist_automations();
                                    self.import_json_text.clear();
                                    self.show_import_box = false;
                                    self.set_toast(true, format!("Imported '{name}'"));
                                }
                                Err(e) => self.set_toast(false, format!("Invalid JSON: {e}")),
                            }
                        }
                    });
                });
            ui.add_space(6.0);
        }

        // Row 2: Selected Routine Header (Name, Repeat, Schedule, Record, Run/Stop)
        let mut modified = false;
        let mut want_start_run = false;
        let mut want_stop_run = false;
        let mut want_toggle_record = false;

        egui::Frame::NONE
            .fill(egui::Color32::from_rgb(24, 28, 38))
            .stroke(egui::Stroke::new(
                1.0_f32,
                if is_recording {
                    egui::Color32::from_rgb(239, 68, 68)
                } else if self.auto_running {
                    egui::Color32::from_rgb(16, 185, 129)
                } else {
                    egui::Color32::from_rgb(48, 58, 78)
                },
            ))
            .corner_radius(9.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let auto = &mut self.automations[self.selected_auto_idx];

                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Name:").size(11.5));
                    if ui
                        .add_enabled(
                            !self.auto_running,
                            egui::TextEdit::singleline(&mut auto.name).desired_width(175.0),
                        )
                        .changed()
                    {
                        modified = true;
                    }

                    ui.label(egui::RichText::new("Repeat:").size(11.5));
                    egui::ComboBox::from_id_salt("repeat_combo")
                        .selected_text(format!("{}x", auto.repeat.max(1)))
                        .width(56.0)
                        .show_ui(ui, |ui| {
                            for n in [1u32, 2, 3, 5, 10, 20] {
                                if ui
                                    .selectable_value(&mut auto.repeat, n, format!("{n}x"))
                                    .changed()
                                {
                                    modified = true;
                                }
                            }
                        });

                    ui.label(egui::RichText::new("Every:").size(11.5));
                    let sched_lbl = if auto.schedule_mins == 0 {
                        "Off".to_string()
                    } else {
                        format!("{}m", auto.schedule_mins)
                    };
                    egui::ComboBox::from_id_salt("sched_combo")
                        .selected_text(sched_lbl)
                        .width(54.0)
                        .show_ui(ui, |ui| {
                            for (mins, lbl) in [
                                (0u32, "Off"),
                                (5, "5m"),
                                (15, "15m"),
                                (30, "30m"),
                                (60, "60m"),
                            ] {
                                if ui
                                    .selectable_value(&mut auto.schedule_mins, mins, lbl)
                                    .changed()
                                {
                                    modified = true;
                                    if mins > 0 {
                                        self.schedule_last_run
                                            .insert(auto.id.clone(), Instant::now());
                                    } else {
                                        self.schedule_last_run.remove(&auto.id);
                                    }
                                }
                            }
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.auto_running {
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("Stop")
                                            .size(12.0)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(egui::Color32::from_rgb(190, 48, 60))
                                    .corner_radius(6.0),
                                )
                                .clicked()
                            {
                                want_stop_run = true;
                            }
                        } else if ui
                            .add_enabled(
                                !targets.is_empty() && !is_recording,
                                egui::Button::new(
                                    egui::RichText::new(format!("Run ({} dev)", targets.len()))
                                        .size(12.0)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(if targets.is_empty() {
                                    egui::Color32::from_rgb(51, 65, 85)
                                } else {
                                    egui::Color32::from_rgb(16, 152, 108)
                                })
                                .corner_radius(6.0),
                            )
                            .on_hover_text(
                                "Run all steps concurrently across the checked online devices in 'Run On' below",
                            )
                            .clicked()
                        {
                            want_start_run = true;
                        }

                        let rec_lbl = if is_recording {
                            "Stop Rec"
                        } else {
                            "Record"
                        };
                        let rec_fill = if is_recording {
                            egui::Color32::from_rgb(220, 38, 38)
                        } else {
                            egui::Color32::from_rgb(71, 85, 105)
                        };
                        if ui
                            .add_enabled(
                                !self.auto_running,
                                egui::Button::new(
                                    egui::RichText::new(rec_lbl)
                                        .size(11.5)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(rec_fill)
                                .corner_radius(6.0),
                            )
                            .on_hover_text(
                                "Click Record, then tap/swipe/scroll/type on any mirrored phone window to capture steps automatically",
                            )
                            .clicked()
                        {
                            want_toggle_record = true;
                        }
                    });
                });

                if is_recording {
                    ui.add_space(5.0);
                    ui.label(
                        egui::RichText::new(
                            "RECORDING LIVE — Interact with any mirrored phone window (tap, swipe, scroll, right-click Back, middle-click Home, type). Steps appear below automatically!",
                        )
                        .size(11.0)
                        .color(egui::Color32::from_rgb(252, 165, 165)),
                    );
                } else if let Some((loop_i, step_i, ref summary)) = self.auto_active_step {
                    ui.add_space(5.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Running Loop {loop_i}/{} · Step {} — {summary}",
                            auto.repeat.max(1),
                            step_i + 1
                        ))
                        .size(11.5)
                        .color(egui::Color32::from_rgb(134, 239, 172)),
                    );
                }
            });

        if want_stop_run {
            self.auto_cancel.store(true, Ordering::Relaxed);
        }
        if want_start_run {
            self.start_selected_automation(ctx);
        }
        if want_toggle_record {
            let next = !is_recording;
            self.push_sync_targets();
            self.sync_ctrl.set_recording(next);
            if next {
                self.set_toast(
                    true,
                    "Recording started — use any mirrored phone window to capture steps",
                );
            } else {
                let remaining = self.sync_ctrl.drain_recorded_steps();
                if !remaining.is_empty() {
                    self.automations[self.selected_auto_idx]
                        .steps
                        .extend(remaining);
                    modified = true;
                }
                self.set_toast(true, "Recording stopped and saved.");
            }
        }

        ui.add_space(6.0);

        // Row 2.5: Per-Automation Device Selector ("Run On:")
        let online_devices: Vec<(String, String)> = self
            .devices
            .iter()
            .filter(|d| d.online)
            .map(|d| (d.serial.clone(), d.display_name()))
            .collect();

        egui::Frame::NONE
            .fill(egui::Color32::from_rgb(20, 24, 34))
            .stroke(egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgb(40, 48, 66),
            ))
            .corner_radius(7.0)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("Run On:")
                            .size(11.5)
                            .strong()
                            .color(egui::Color32::from_rgb(148, 163, 184)),
                    );
                    if online_devices.is_empty() {
                        ui.label(
                            egui::RichText::new("No online devices connected")
                                .size(11.0)
                                .color(egui::Color32::from_rgb(100, 116, 139)),
                        );
                    } else {
                        let auto = &mut self.automations[self.selected_auto_idx];
                        if ui
                            .add_enabled(!self.auto_running, egui::Button::new("All").small())
                            .clicked()
                        {
                            auto.excluded_serials.clear();
                            modified = true;
                        }
                        if ui
                            .add_enabled(!self.auto_running, egui::Button::new("None").small())
                            .clicked()
                        {
                            auto.excluded_serials =
                                online_devices.iter().map(|(s, _)| s.clone()).collect();
                            modified = true;
                        }
                        ui.separator();
                        for (serial, name) in &online_devices {
                            let mut checked = !auto.excluded_serials.contains(serial);
                            if ui
                                .add_enabled(
                                    !self.auto_running,
                                    egui::Checkbox::new(&mut checked, name),
                                )
                                .on_hover_text(serial)
                                .changed()
                            {
                                if checked {
                                    auto.excluded_serials.retain(|s| s != serial);
                                } else if !auto.excluded_serials.contains(serial) {
                                    auto.excluded_serials.push(serial.clone());
                                }
                                modified = true;
                            }
                        }
                    }
                });
            });

        ui.add_space(6.0);

        // Row 3: "+ Add Step" plain-English visual chip palette
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Add Step:")
                    .size(11.5)
                    .strong()
                    .color(egui::Color32::from_rgb(148, 163, 184)),
            );
            let mut add_step: Option<AutomationStep> = None;
            let enabled = !self.auto_running;

            if ui
                .add_enabled(enabled, egui::Button::new("+ Unlock").corner_radius(5.0))
                .on_hover_text(
                    "Wake screen, swipe up, and automatically enter each phone's saved Note/PIN if locked",
                )
                .clicked()
            {
                add_step = Some(AutomationStep::Unlock { pin: String::new() });
            }

            if ui
                .add_enabled(enabled, egui::Button::new("+ Website").corner_radius(5.0))
                .clicked()
            {
                add_step = Some(AutomationStep::OpenUrl {
                    url: "https://www.google.com".to_string(),
                    browser: "chrome".to_string(),
                });
            }
            if ui
                .add_enabled(enabled, egui::Button::new("+ App/Game").corner_radius(5.0))
                .clicked()
            {
                add_step = Some(AutomationStep::LaunchApp {
                    package: "com.android.chrome".to_string(),
                });
            }
            if ui
                .add_enabled(enabled, egui::Button::new("+ Tap Text").corner_radius(5.0))
                .clicked()
            {
                add_step = Some(AutomationStep::TapText {
                    query: "Continue".to_string(),
                    exact: false,
                });
            }
            if ui
                .add_enabled(enabled, egui::Button::new("+ If Text->Tap").corner_radius(5.0))
                .on_hover_text("Optional conditional tap: taps if visible on screen, skips cleanly if absent (great for popups)")
                .clicked()
            {
                add_step = Some(AutomationStep::IfTextTap {
                    query: "Skip".to_string(),
                    exact: false,
                });
            }
            if ui
                .add_enabled(enabled, egui::Button::new("+ Wait Text").corner_radius(5.0))
                .clicked()
            {
                add_step = Some(AutomationStep::WaitText {
                    query: "Loaded".to_string(),
                    timeout_secs: 12,
                });
            }
            if ui
                .add_enabled(enabled, egui::Button::new("+ Scroll").corner_radius(5.0))
                .clicked()
            {
                add_step = Some(AutomationStep::Scroll {
                    direction: "up".to_string(),
                });
            }
            if ui
                .add_enabled(enabled, egui::Button::new("+ Type").corner_radius(5.0))
                .clicked()
            {
                add_step = Some(AutomationStep::TypeText {
                    text: "hello".to_string(),
                });
            }
            if ui
                .add_enabled(enabled, egui::Button::new("+ Button").corner_radius(5.0))
                .clicked()
            {
                add_step = Some(AutomationStep::PressKey {
                    keycode: "HOME".to_string(),
                });
            }
            if ui
                .add_enabled(enabled, egui::Button::new("+ Wait").corner_radius(5.0))
                .clicked()
            {
                add_step = Some(AutomationStep::Wait { ms: 1000 });
            }
            if ui
                .add_enabled(enabled, egui::Button::new("+ Shot").corner_radius(5.0))
                .clicked()
            {
                add_step = Some(AutomationStep::Screenshot);
            }

            if let Some(first_online) = targets.first().cloned() {
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new(
                            egui::RichText::new("Load Apps")
                                .size(11.0)
                                .color(egui::Color32::from_rgb(147, 197, 253)),
                        )
                        .corner_radius(5.0),
                    )
                    .on_hover_text("Load installed app/game package names from your connected phone")
                    .clicked()
                {
                    self.send(WorkerCmd::LoadPackages(first_online));
                }
            }

            if let Some(step) = add_step {
                self.automations[self.selected_auto_idx].steps.push(step);
                modified = true;
            }
        });

        ui.add_space(8.0);

        // Row 4: Visual Step Cards List
        let active_step_idx = self.auto_active_step.as_ref().map(|(_, idx, _)| *idx);
        let mut move_up: Option<usize> = None;
        let mut move_down: Option<usize> = None;
        let mut remove_idx: Option<usize> = None;
        let mut detect_app_for_step: Option<usize> = None;
        let pkgs = self.installed_packages.clone();

        let step_count = self.automations[self.selected_auto_idx].steps.len();

        egui::ScrollArea::vertical()
            .id_salt("automation_steps_scroll")
            .show(ui, |ui| {
                if step_count == 0 {
                    ui.vertical_centered(|ui| {
                        ui.add_space(36.0);
                        ui.label(
                            egui::RichText::new("No steps yet")
                                .size(15.0)
                                .strong()
                                .color(egui::Color32::from_rgb(203, 213, 225)),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "Click any '+ Add Step' button above, or click 'Record' and use a mirrored phone window.",
                            )
                            .size(12.0)
                            .color(egui::Color32::from_rgb(148, 163, 184)),
                        );
                    });
                } else {
                    let steps = &mut self.automations[self.selected_auto_idx].steps;
                    for (idx, step) in steps.iter_mut().enumerate() {
                        let is_active = active_step_idx == Some(idx);
                        let border = if is_active {
                            egui::Color32::from_rgb(34, 197, 94)
                        } else {
                            egui::Color32::from_rgb(44, 52, 68)
                        };
                        let bg = if is_active {
                            egui::Color32::from_rgb(18, 42, 36)
                        } else {
                            egui::Color32::from_rgb(24, 28, 38)
                        };

                        egui::Frame::NONE
                            .fill(bg)
                            .stroke(egui::Stroke::new(1.0_f32, border))
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("{}.", idx + 1))
                                            .strong()
                                            .size(12.0)
                                            .color(egui::Color32::from_rgb(148, 163, 184)),
                                    );
                                    badge(
                                        ui,
                                        step.kind_label(),
                                        step_badge_color(step),
                                    );

                                    ui.add_enabled_ui(!self.auto_running, |ui| {
                                        let (chg, want_detect) =
                                            render_step_editor(ui, idx, step, &pkgs);
                                        modified |= chg;
                                        if want_detect {
                                            detect_app_for_step = Some(idx);
                                        }
                                    });

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add_enabled(
                                                    !self.auto_running,
                                                    egui::Button::new("x").small(),
                                                )
                                                .clicked()
                                            {
                                                remove_idx = Some(idx);
                                            }
                                            if idx + 1 < step_count
                                                && ui
                                                    .add_enabled(
                                                        !self.auto_running,
                                                        egui::Button::new("v").small(),
                                                    )
                                                    .clicked()
                                            {
                                                move_down = Some(idx);
                                            }
                                            if idx > 0
                                                && ui
                                                    .add_enabled(
                                                        !self.auto_running,
                                                        egui::Button::new("^").small(),
                                                    )
                                                    .clicked()
                                            {
                                                move_up = Some(idx);
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(5.0);
                    }
                }

                // Recent Run Log
                if !self.auto_run_logs.is_empty() {
                    ui.add_space(8.0);
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(18, 22, 30))
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            egui::Color32::from_rgb(38, 46, 62),
                        ))
                        .corner_radius(7.0)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new("Last Run Log")
                                    .size(11.5)
                                    .strong()
                                    .color(egui::Color32::from_rgb(203, 213, 225)),
                            );
                            for entry in self.auto_run_logs.iter().rev().take(8).rev() {
                                let color = if entry.ok {
                                    egui::Color32::from_rgb(134, 239, 172)
                                } else {
                                    egui::Color32::from_rgb(252, 165, 165)
                                };
                                let tag = if entry.ok { "OK" } else { "WARN" };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "[L{} S{}] [{tag}] {} — {}",
                                        entry.loop_index,
                                        entry.step_index + 1,
                                        entry.step_summary,
                                        entry.detail
                                    ))
                                    .size(10.5)
                                    .color(color),
                                );
                            }
                        });
                }
            });

        if let Some(step_idx) = detect_app_for_step {
            if targets.is_empty() {
                self.set_toast(false, "Connect and unlock a phone with the app/game open first.");
            } else {
                self.send(WorkerCmd::DetectOpenApp {
                    serials: targets,
                    auto_idx: self.selected_auto_idx,
                    step_idx,
                });
            }
        }
        let steps = &mut self.automations[self.selected_auto_idx].steps;
        if let Some(i) = move_up {
            steps.swap(i, i - 1);
            modified = true;
        }
        if let Some(i) = move_down {
            steps.swap(i, i + 1);
            modified = true;
        }
        if let Some(i) = remove_idx {
            steps.remove(i);
            modified = true;
        }
        if modified {
            self.persist_automations();
        }
    }
}

fn now_ms_id() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn step_badge_color(step: &AutomationStep) -> egui::Color32 {
    match step {
        AutomationStep::Unlock { .. } => egui::Color32::from_rgb(245, 158, 11),
        AutomationStep::OpenUrl { .. } | AutomationStep::LaunchApp { .. } => {
            egui::Color32::from_rgb(56, 189, 248)
        }
        AutomationStep::TapText { .. }
        | AutomationStep::IfTextTap { .. }
        | AutomationStep::TapPos { .. }
        | AutomationStep::TypeText { .. } => egui::Color32::from_rgb(34, 197, 94),
        AutomationStep::Scroll { .. } | AutomationStep::SwipePos { .. } => {
            egui::Color32::from_rgb(167, 139, 250)
        }
        AutomationStep::Wait { .. } | AutomationStep::WaitText { .. } => {
            egui::Color32::from_rgb(251, 191, 36)
        }
        AutomationStep::PressKey { .. } | AutomationStep::Screenshot => {
            egui::Color32::from_rgb(148, 163, 184)
        }
    }
}

fn render_step_editor(
    ui: &mut egui::Ui,
    idx: usize,
    step: &mut AutomationStep,
    installed_packages: &[String],
) -> (bool, bool) {
    let mut changed = false;
    let mut want_detect_open_app = false;
    match step {
        AutomationStep::Unlock { pin } => {
            changed |= ui
                .add(
                    egui::TextEdit::singleline(pin)
                        .password(true)
                        .hint_text("Auto (uses each phone's saved Note/PIN)")
                        .desired_width(245.0),
                )
                .on_hover_text(
                    "Leave blank to automatically use each device's own saved Note/PIN from the Devices tab, or type a custom PIN here",
                )
                .changed();
        }
        AutomationStep::OpenUrl { url, browser } => {
            changed |= ui
                .add(
                    egui::TextEdit::singleline(url)
                        .hint_text("https://...")
                        .desired_width(210.0),
                )
                .changed();
            let b_lbl = if browser == "chrome" {
                "Chrome"
            } else {
                "Default"
            };
            egui::ComboBox::from_id_salt(("browser_cb", idx))
                .selected_text(b_lbl)
                .width(74.0)
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(browser, "chrome".to_string(), "Chrome")
                        .changed();
                    changed |= ui
                        .selectable_value(browser, String::new(), "Default")
                        .changed();
                });
        }
        AutomationStep::LaunchApp { package } => {
            changed |= ui
                .add(
                    egui::TextEdit::singleline(package)
                        .hint_text("com.example.app")
                        .desired_width(165.0),
                )
                .changed();
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("Use Open App")
                            .size(10.5)
                            .color(egui::Color32::from_rgb(134, 239, 172)),
                    )
                    .corner_radius(4.0),
                )
                .on_hover_text(
                    "Open the app/game on your phone first, then click here to auto-fill its exact package ID",
                )
                .clicked()
            {
                want_detect_open_app = true;
            }
            if !installed_packages.is_empty() {
                egui::ComboBox::from_id_salt(("pkg_cb", idx))
                    .selected_text("Pick...")
                    .width(64.0)
                    .show_ui(ui, |ui| {
                        for p in installed_packages {
                            if ui.selectable_label(package == p, p).clicked() {
                                *package = p.clone();
                                changed = true;
                            }
                        }
                    });
            }
        }
        AutomationStep::TapText { query, exact } | AutomationStep::IfTextTap { query, exact } => {
            changed |= ui
                .add(
                    egui::TextEdit::singleline(query)
                        .hint_text("Visible button text")
                        .desired_width(180.0),
                )
                .changed();
            changed |= ui.checkbox(exact, "Exact").changed();
        }
        AutomationStep::WaitText {
            query,
            timeout_secs,
        } => {
            changed |= ui
                .add(
                    egui::TextEdit::singleline(query)
                        .hint_text("Text to wait for")
                        .desired_width(165.0),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(timeout_secs)
                        .range(1..=120)
                        .suffix("s"),
                )
                .changed();
        }
        AutomationStep::Scroll { direction } => {
            let lbl = match direction.as_str() {
                "up" => "Scroll Down (feed)",
                "down" => "Scroll Up (feed)",
                "left" => "Next Page (->)",
                "right" => "Prev Page (<-)",
                other => other,
            };
            egui::ComboBox::from_id_salt(("scroll_cb", idx))
                .selected_text(lbl)
                .width(150.0)
                .show_ui(ui, |ui| {
                    for (val, text) in [
                        ("up", "Scroll Down (feed)"),
                        ("down", "Scroll Up (feed)"),
                        ("left", "Next Page (->)"),
                        ("right", "Prev Page (<-)"),
                    ] {
                        changed |= ui
                            .selectable_value(direction, val.to_string(), text)
                            .changed();
                    }
                });
        }
        AutomationStep::TapPos { nx, ny } => {
            let mut x_pct = *nx * 100.0;
            let mut y_pct = *ny * 100.0;
            ui.label(egui::RichText::new("X:").size(11.0));
            if ui
                .add(egui::DragValue::new(&mut x_pct).range(0.0..=100.0).suffix("%").speed(0.5))
                .changed()
            {
                *nx = (x_pct / 100.0).clamp(0.0, 1.0);
                changed = true;
            }
            ui.label(egui::RichText::new("Y:").size(11.0));
            if ui
                .add(egui::DragValue::new(&mut y_pct).range(0.0..=100.0).suffix("%").speed(0.5))
                .changed()
            {
                *ny = (y_pct / 100.0).clamp(0.0, 1.0);
                changed = true;
            }
        }
        AutomationStep::SwipePos {
            nx1,
            ny1,
            nx2,
            ny2,
            duration_ms,
        } => {
            ui.label(
                egui::RichText::new(format!(
                    "({:.0}%,{:.0}%) -> ({:.0}%,{:.0}%)",
                    *nx1 * 100.0,
                    *ny1 * 100.0,
                    *nx2 * 100.0,
                    *ny2 * 100.0
                ))
                .monospace()
                .size(11.0),
            );
            changed |= ui
                .add(
                    egui::DragValue::new(duration_ms)
                        .range(100..=1500)
                        .suffix("ms"),
                )
                .changed();
        }
        AutomationStep::TypeText { text } => {
            changed |= ui
                .add(
                    egui::TextEdit::singleline(text)
                        .hint_text("Text to type")
                        .desired_width(210.0),
                )
                .changed();
        }
        AutomationStep::PressKey { keycode } => {
            egui::ComboBox::from_id_salt(("key_cb", idx))
                .selected_text(keycode.as_str())
                .width(120.0)
                .show_ui(ui, |ui| {
                    for k in [
                        "HOME",
                        "BACK",
                        "APP_SWITCH",
                        "WAKEUP",
                        "ENTER",
                        "VOLUME_UP",
                        "VOLUME_DOWN",
                        "SLEEP",
                    ] {
                        changed |= ui
                            .selectable_value(keycode, k.to_string(), k)
                            .changed();
                    }
                });
        }
        AutomationStep::Wait { ms } => {
            let mut secs = *ms as f64 / 1000.0;
            if ui
                .add(
                    egui::DragValue::new(&mut secs)
                        .range(0.1..=60.0)
                        .speed(0.1)
                        .suffix(" s"),
                )
                .changed()
            {
                *ms = (secs * 1000.0).round() as u64;
                changed = true;
            }
        }
        AutomationStep::Screenshot => {
            ui.label(
                egui::RichText::new("Saves PNG of each checked phone to Pictures\\ADB Mirror")
                    .size(11.0)
                    .color(egui::Color32::from_rgb(148, 163, 184)),
            );
        }
    }
    (changed, want_detect_open_app)
}

fn badge(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    let bg = egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28);
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(5, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(10.5).strong().color(color));
        });
}

fn configure_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = egui::Color32::from_rgb(15, 17, 23);
    visuals.panel_fill = egui::Color32::from_rgb(15, 17, 23);
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(35, 42, 56);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(48, 57, 76);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(58, 69, 92);
    ctx.set_visuals(visuals);
}

fn make_app_icon() -> egui::IconData {
    let w = 32usize;
    let h = 32usize;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            let in_body = (7..=24).contains(&x) && (2..=29).contains(&y);
            let in_screen = (9..=22).contains(&x) && (5..=25).contains(&y);
            let is_home_dot = (14..=17).contains(&x) && (27..=28).contains(&y);

            if in_screen {
                rgba[idx] = 16;
                rgba[idx + 1] = (140 + (y * 3).min(75)) as u8;
                rgba[idx + 2] = (120 + (x * 4).min(90)) as u8;
                rgba[idx + 3] = 255;
            } else if is_home_dot {
                rgba[idx] = 148;
                rgba[idx + 1] = 163;
                rgba[idx + 2] = 184;
                rgba[idx + 3] = 255;
            } else if in_body {
                rgba[idx] = 30;
                rgba[idx + 1] = 41;
                rgba[idx + 2] = 59;
                rgba[idx + 3] = 255;
            }
        }
    }
    egui::IconData {
        rgba,
        width: w as u32,
        height: h as u32,
    }
}

fn main() -> eframe::Result<()> {
    if !acquire_single_instance_or_focus() {
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ADB Mirror")
            .with_inner_size([690.0, 600.0])
            .with_min_inner_size([560.0, 420.0])
            .with_icon(make_app_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "ADB Mirror",
        options,
        Box::new(|cc| Ok(Box::new(MirrorApp::new(cc)))),
    )
}
