#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use adb_mirror::{
    adb_connect, adb_disconnect, capture_screenshot, enable_wireless_adb, find_adb, find_scrcpy,
    list_devices, load_config, save_config, start_all, start_mirror, stop_all, stop_mirror,
    DeviceInfo, MirrorOptions, Transport,
};
use eframe::egui;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

enum WorkerCmd {
    Refresh,
    Start {
        serial: String,
        model: Option<String>,
        opts: MirrorOptions,
    },
    StartAll(MirrorOptions),
    Stop(String),
    StopAll,
    Connect(String),
    Disconnect(String),
    EnableWireless(String),
    Screenshot(String),
}

enum WorkerEvent {
    Devices {
        devices: Result<Vec<DeviceInfo>, String>,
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
    devices: Vec<DeviceInfo>,
    last_error: Option<String>,
    toast: Option<Toast>,
    options: MirrorOptions,
    wifi_input: String,
    show_settings: bool,
    busy: bool,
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
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    WorkerCmd::Refresh => {
                        let devices = list_devices();
                        let _ = evt_tx.send(WorkerEvent::Devices { devices });
                    }
                    WorkerCmd::Start {
                        serial,
                        model,
                        opts,
                    } => {
                        let ev = match start_mirror(&serial, model.as_deref(), &opts, false) {
                            Ok(r) => WorkerEvent::Toast {
                                ok: true,
                                message: r.message,
                            },
                            Err(e) => WorkerEvent::Toast { ok: false, message: e },
                        };
                        let _ = evt_tx.send(ev);
                        let _ = evt_tx.send(WorkerEvent::Devices {
                            devices: list_devices(),
                        });
                    }
                    WorkerCmd::StartAll(opts) => {
                        let ev = match start_all(&opts, false) {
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
                            Err(e) => WorkerEvent::Toast { ok: false, message: e },
                        };
                        let _ = evt_tx.send(ev);
                        let _ = evt_tx.send(WorkerEvent::Devices {
                            devices: list_devices(),
                        });
                    }
                    WorkerCmd::Stop(serial) => {
                        let ev = match stop_mirror(&serial) {
                            Ok(r) => WorkerEvent::Toast {
                                ok: true,
                                message: r.message,
                            },
                            Err(e) => WorkerEvent::Toast { ok: false, message: e },
                        };
                        let _ = evt_tx.send(ev);
                        let _ = evt_tx.send(WorkerEvent::Devices {
                            devices: list_devices(),
                        });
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
                            Err(e) => WorkerEvent::Toast { ok: false, message: e },
                        };
                        let _ = evt_tx.send(ev);
                        let _ = evt_tx.send(WorkerEvent::Devices {
                            devices: list_devices(),
                        });
                    }
                    WorkerCmd::Connect(addr) => {
                        let ev = match adb_connect(&addr) {
                            Ok(msg) => WorkerEvent::Toast {
                                ok: true,
                                message: msg,
                            },
                            Err(e) => WorkerEvent::Toast { ok: false, message: e },
                        };
                        let _ = evt_tx.send(ev);
                        let _ = evt_tx.send(WorkerEvent::Devices {
                            devices: list_devices(),
                        });
                    }
                    WorkerCmd::Disconnect(addr) => {
                        let ev = match adb_disconnect(Some(&addr)) {
                            Ok(msg) => WorkerEvent::Toast {
                                ok: true,
                                message: msg,
                            },
                            Err(e) => WorkerEvent::Toast { ok: false, message: e },
                        };
                        let _ = evt_tx.send(ev);
                        let _ = evt_tx.send(WorkerEvent::Devices {
                            devices: list_devices(),
                        });
                    }
                    WorkerCmd::EnableWireless(serial) => {
                        let ev = match enable_wireless_adb(&serial, 5555) {
                            Ok(target) => WorkerEvent::Toast {
                                ok: true,
                                message: format!("Wireless ADB ready at {target}"),
                            },
                            Err(e) => WorkerEvent::Toast { ok: false, message: e },
                        };
                        let _ = evt_tx.send(ev);
                        let _ = evt_tx.send(WorkerEvent::Devices {
                            devices: list_devices(),
                        });
                    }
                    WorkerCmd::Screenshot(serial) => {
                        let ev = match capture_screenshot(&serial, None) {
                            Ok(path) => WorkerEvent::Toast {
                                ok: true,
                                message: format!("Saved screenshot: {}", path.display()),
                            },
                            Err(e) => WorkerEvent::Toast { ok: false, message: e },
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
            devices: Vec::new(),
            last_error: None,
            toast: None,
            options,
            wifi_input: String::new(),
            show_settings: false,
            busy: true,
            last_poll: Instant::now(),
            auto_mirrored_once: false,
            adb_ready: find_adb().is_some(),
            scrcpy_ready: find_scrcpy().is_some(),
        }
    }

    fn send(&mut self, cmd: WorkerCmd) {
        self.busy = true;
        let _ = self.cmd_tx.send(cmd);
    }

    fn persist_options(&self) {
        let _ = save_config(&self.options);
    }

    fn poll_events(&mut self) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::Devices { devices } => {
                    self.busy = false;
                    match devices {
                        Ok(list) => {
                            self.last_error = None;
                            self.devices = list;
                            if self.options.auto_mirror_on_launch && !self.auto_mirrored_once {
                                self.auto_mirrored_once = true;
                                let has_unmirrored_online =
                                    self.devices.iter().any(|d| d.online && !d.mirroring);
                                if has_unmirrored_online {
                                    let opts = self.options.clone();
                                    self.send(WorkerCmd::StartAll(opts));
                                }
                            }
                        }
                        Err(err) => {
                            self.last_error = Some(err);
                        }
                    }
                }
                WorkerEvent::Toast { ok, message } => {
                    self.toast = Some(Toast {
                        ok,
                        message,
                        created: Instant::now(),
                    });
                }
            }
        }
    }
}

impl eframe::App for MirrorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events();

        // Auto-refresh devices every 2 seconds without blocking UI
        if self.last_poll.elapsed() >= Duration::from_secs(2) {
            self.last_poll = Instant::now();
            let _ = self.cmd_tx.send(WorkerCmd::Refresh);
        }
        ctx.request_repaint_after(Duration::from_millis(800));

        // Expire old success toasts after 6 seconds
        if let Some(ref t) = self.toast {
            if t.ok && t.created.elapsed() >= Duration::from_secs(6) {
                self.toast = None;
            }
        }

        let online_count = self.devices.iter().filter(|d| d.online).count();
        let mirroring_count = self.devices.iter().filter(|d| d.mirroring).count();

        // Top Header Bar
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(20, 23, 30))
                    .inner_margin(egui::Margin::symmetric(16, 12)),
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
                        let gear_label = if self.show_settings {
                            "Options ▲"
                        } else {
                            "Options ▼"
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(gear_label).size(12.5),
                                )
                                .corner_radius(6.0),
                            )
                            .clicked()
                        {
                            self.show_settings = !self.show_settings;
                        }

                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Refresh").size(12.5))
                                    .corner_radius(6.0),
                            )
                            .clicked()
                        {
                            self.send(WorkerCmd::Refresh);
                        }

                        if mirroring_count > 0 {
                            let stop_btn = egui::Button::new(
                                egui::RichText::new("Stop All")
                                    .size(12.5)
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
                                .size(12.5)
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
                            self.send(WorkerCmd::StartAll(opts));
                        }
                    });
                });
            });

        // Bottom Bar: Wireless Connect + Toast
        egui::TopBottomPanel::bottom("footer")
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(20, 23, 30))
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Wi-Fi ADB:")
                            .size(12.0)
                            .color(egui::Color32::from_rgb(148, 163, 184)),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.wifi_input)
                            .hint_text("192.168.1.50:5555")
                            .desired_width(ui.available_width() - 88.0),
                    );
                    let enter_pressed =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let connect_clicked = ui
                        .add(
                            egui::Button::new(egui::RichText::new("Connect").size(12.5))
                                .fill(egui::Color32::from_rgb(37, 99, 235))
                                .corner_radius(6.0),
                        )
                        .clicked();

                    if (enter_pressed || connect_clicked) && !self.wifi_input.trim().is_empty() {
                        let addr = self.wifi_input.trim().to_string();
                        self.send(WorkerCmd::Connect(addr));
                    }
                });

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
                    .inner_margin(egui::Margin::symmetric(16, 12)),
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

                // Collapsible Settings Panel
                if self.show_settings {
                    let mut changed = false;
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(24, 28, 38))
                        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(44, 52, 68)))
                        .corner_radius(8.0)
                        .inner_margin(12.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new("Mirror Options (applied to new sessions)")
                                    .size(12.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(203, 213, 225)),
                            );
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
                                                .selectable_value(&mut self.options.max_size, val, lbl)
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
                                                .selectable_value(&mut self.options.max_fps, val, lbl)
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
                    ui.add_space(10.0);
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
                        ui.add_space(70.0);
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

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for dev in &devices_snapshot {
                            if let Some(cmd) =
                                render_device_card(ui, dev, &self.options, self.scrcpy_ready)
                            {
                                pending_cmd = Some(cmd);
                            }
                            ui.add_space(8.0);
                        }
                    });

                    if let Some(cmd) = pending_cmd {
                        self.send(cmd);
                    }
                }
            });
    }
}

fn render_device_card(
    ui: &mut egui::Ui,
    dev: &DeviceInfo,
    opts: &MirrorOptions,
    scrcpy_ready: bool,
) -> Option<WorkerCmd> {
    let mut action = None;

    let border_color = if dev.mirroring {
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
                // Left side: status + device info
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let (dot_color, status_text) = if dev.mirroring {
                            (egui::Color32::from_rgb(34, 197, 94), "MIRRORING")
                        } else if dev.online {
                            (egui::Color32::from_rgb(56, 189, 248), "ONLINE")
                        } else if dev.state == "unauthorized" {
                            (egui::Color32::from_rgb(245, 158, 11), "UNAUTHORIZED")
                        } else {
                            (egui::Color32::from_rgb(148, 163, 184), "OFFLINE")
                        };

                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(9.0, 9.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(rect.center(), 4.5, dot_color);

                        ui.label(
                            egui::RichText::new(dev.display_name())
                                .size(14.5)
                                .strong()
                                .color(egui::Color32::from_rgb(241, 245, 249)),
                        );

                        badge(ui, status_text, dot_color);
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&dev.serial)
                                .monospace()
                                .size(11.5)
                                .color(egui::Color32::from_rgb(148, 163, 184)),
                        );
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
                        if let Some(pid) = dev.mirror_pid {
                            ui.label(
                                egui::RichText::new(format!("PID {pid}"))
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(100, 116, 139)),
                            );
                        }
                    });

                    if dev.state == "unauthorized" {
                        ui.add_space(3.0);
                        ui.label(
                            egui::RichText::new("Tap 'Allow USB debugging' on the phone screen.")
                                .size(11.5)
                                .color(egui::Color32::from_rgb(251, 191, 36)),
                        );
                    }
                });

                // Right side: action buttons
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if dev.mirroring {
                        let stop_btn = egui::Button::new(
                            egui::RichText::new("Stop")
                                .size(12.5)
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(egui::Color32::from_rgb(190, 48, 60))
                        .min_size(egui::vec2(68.0, 30.0))
                        .corner_radius(7.0);
                        if ui.add(stop_btn).clicked() {
                            action = Some(WorkerCmd::Stop(dev.serial.clone()));
                        }
                    } else {
                        let start_btn = egui::Button::new(
                            egui::RichText::new("Mirror")
                                .size(12.5)
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(if dev.online {
                            egui::Color32::from_rgb(16, 152, 108)
                        } else {
                            egui::Color32::from_rgb(51, 65, 85)
                        })
                        .min_size(egui::vec2(68.0, 30.0))
                        .corner_radius(7.0);
                        if ui
                            .add_enabled(dev.online && scrcpy_ready, start_btn)
                            .clicked()
                        {
                            action = Some(WorkerCmd::Start {
                                serial: dev.serial.clone(),
                                model: dev.model.clone(),
                                opts: opts.clone(),
                            });
                        }
                    }

                    if dev.online {
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Shot").size(11.5))
                                    .min_size(egui::vec2(44.0, 30.0))
                                    .corner_radius(7.0),
                            )
                            .on_hover_text("Save PNG screenshot to Pictures\\ADB Mirror")
                            .clicked()
                        {
                            action = Some(WorkerCmd::Screenshot(dev.serial.clone()));
                        }

                        if dev.transport == Transport::Usb {
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new("Wi-Fi").size(11.5))
                                        .min_size(egui::vec2(46.0, 30.0))
                                        .corner_radius(7.0),
                                )
                                .on_hover_text("Switch this USB device to Wi-Fi ADB (tcpip 5555)")
                                .clicked()
                            {
                                action = Some(WorkerCmd::EnableWireless(dev.serial.clone()));
                            }
                        } else if dev.transport == Transport::Wifi {
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new("Drop").size(11.5))
                                        .min_size(egui::vec2(44.0, 30.0))
                                        .corner_radius(7.0),
                                )
                                .on_hover_text("Disconnect this Wi-Fi ADB device")
                                .clicked()
                            {
                                action = Some(WorkerCmd::Disconnect(dev.serial.clone()));
                            }
                        }
                    }
                });
            });
        });

    action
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
                // Emerald-teal screen gradient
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
            .with_inner_size([560.0, 520.0])
            .with_min_inner_size([460.0, 360.0])
            .with_icon(make_app_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "ADB Mirror",
        options,
        Box::new(|cc| Ok(Box::new(MirrorApp::new(cc)))),
    )
}
