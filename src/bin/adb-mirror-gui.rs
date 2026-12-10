#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use adb_mirror::sync::{SyncController, SyncTarget};
use adb_mirror::{
    adb_connect, adb_disconnect, adb_pair, broadcast_click_text, broadcast_keyevent,
    broadcast_scroll, capture_screenshot, enable_wireless_adb, find_adb, find_scrcpy,
    forget_wifi_host, last_session_disconnected_unexpectedly, list_devices, load_config,
    open_screenshots_folder, save_config, set_device_alias, set_device_note, start_all,
    start_mirror, stop_all, stop_mirror, tile_mirror_windows, DeviceInfo, MirrorOptions, Transport,
};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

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
}

enum WorkerEvent {
    Devices {
        devices: Result<Vec<DeviceInfo>, String>,
        saved_wifi_hosts: Vec<String>,
    },
    Toast {
        ok: bool,
        message: String,
    },
}

struct Toast {
    ok: bool,
    message: String,
    created: Instant,
}

struct MirrorApp {
    cmd_tx: Sender<WorkerCmd>,
    evt_rx: Receiver<WorkerEvent>,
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
        let ctx = cc.egui_ctx.clone();

        thread::spawn(move || {
            let emit_refresh = |tx: &Sender<WorkerEvent>| {
                let devices = list_devices();
                let saved_wifi_hosts = load_config().saved_wifi_hosts;
                let _ = tx.send(WorkerEvent::Devices {
                    devices,
                    saved_wifi_hosts,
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
                }
                ctx.request_repaint();
            }
        });

        let options = load_config();
        let _ = cmd_tx.send(WorkerCmd::Refresh);

        Self {
            cmd_tx,
            evt_rx,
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
                } => {
                    self.options.saved_wifi_hosts = saved_wifi_hosts;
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
            }
        }
    }
}

impl eframe::App for MirrorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events();

        if self.last_poll.elapsed() >= Duration::from_secs(2) {
            self.last_poll = Instant::now();
            let _ = self.cmd_tx.send(WorkerCmd::Refresh);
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
                        ui.label(
                            egui::RichText::new("ADB Mirror")
                                .size(19.0)
                                .strong()
                                .color(egui::Color32::from_rgb(241, 245, 249)),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{online_count} online  ·  {mirroring_count} mirroring"
                            ))
                            .size(12.0)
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
                // Missing tool warnings
                if !self.adb_ready || !self.scrcpy_ready {
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(69, 24, 30))
                        .corner_radius(8.0)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let msg = if !self.adb_ready {
                                "adb.exe not found. Install Android Platform Tools."
                            } else {
                                "scrcpy.exe not found. Install via: winget install Genymobile.scrcpy"
                            };
                            ui.label(
                                egui::RichText::new(msg)
                                    .color(egui::Color32::from_rgb(252, 165, 165))
                                    .size(12.5),
                            );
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

                            // Quick 1-click broadcast buttons for all checked online devices
                            let targets = self.synced_online_serials();
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ADB Mirror")
            .with_inner_size([620.0, 560.0])
            .with_min_inner_size([520.0, 400.0])
            .with_icon(make_app_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "ADB Mirror",
        options,
        Box::new(|cc| Ok(Box::new(MirrorApp::new(cc)))),
    )
}
