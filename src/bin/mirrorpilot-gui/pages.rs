//! Group Control and Settings screens.
//!
//! They carry every control the old Sync bar and Options drawer had, in plain wording.

use super::*;
use crate::devices::segmented;
use crate::icons::{self, Icon};
use crate::shell;
use crate::theme::{self, ThemeChoice};
use crate::widgets::{self, Btn, Kind, Tone};

impl MirrorApp {
    pub(super) fn group_page(&mut self, ui: &mut egui::Ui) {
        let p = theme::pal(ui.ctx());
        let sync_on = self.sync_ctrl.is_enabled();
        let included: Vec<String> = self.synced_online_serials();
        let mirrored_included = self
            .devices
            .iter()
            .filter(|d| d.online && d.mirroring && !self.sync_excluded.contains(&d.serial))
            .count();

        let mut toggle = false;
        shell::top_bar(ui, &p, "Group Control", |ui| {
            if sync_on {
                toggle = Btn::new(Kind::Danger, "Stop controlling together")
                    .icon(Icon::Stop)
                    .show(ui)
                    .clicked();
                widgets::pill(ui, Tone::Live, &format!("On · {mirrored_included} phones"));
            } else {
                toggle = Btn::primary("Start controlling together")
                    .icon(Icon::Group)
                    .enabled(!included.is_empty())
                    .show(ui)
                    .on_hover_text(
                        "What you do in one phone window happens on every included phone",
                    )
                    .clicked();
            }
        });
        if toggle {
            let next = !sync_on;
            self.push_sync_targets();
            self.sync_ctrl.set_enabled(next);
            if next {
                self.set_toast(true, format!("Controlling {mirrored_included} phones together — what you do on one happens on all."));
            } else {
                self.set_toast(true, "Stopped controlling together.");
            }
        }

        let mut cmds: Vec<WorkerCmd> = Vec::new();
        let mut membership_changed = false;
        shell::page_body(ui, &p, |ui| {
            // Phones included.
            widgets::section(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::heading(ui, "Phones in the group");
                widgets::muted(ui, "Only mirrored phones follow along. Taps, swipes, scrolling and typing in any of their windows are repeated on the others.");
                ui.add_space(6.0);
                if self.devices.iter().all(|d| !d.online) {
                    widgets::muted(ui, "No phone is connected yet.");
                }
                for d in self.devices.iter().filter(|d| d.online) {
                    ui.horizontal(|ui| {
                        let inc = !self.sync_excluded.contains(&d.serial);
                        if widgets::select_box(ui, inc, "Include in the group").clicked() {
                            if inc {
                                self.sync_excluded.insert(d.serial.clone());
                            } else {
                                self.sync_excluded.remove(&d.serial);
                            }
                            membership_changed = true;
                        }
                        ui.label(egui::RichText::new(d.display_name()).color(p.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if d.mirroring {
                                widgets::pill(ui, Tone::Live, "Mirroring");
                            } else if Btn::secondary("Mirror").icon(Icon::Play).small().enabled(self.scrcpy_ready).show(ui).clicked() {
                                cmds.push(WorkerCmd::Start {
                                    serial: d.serial.clone(),
                                    label: d.display_name(),
                                    opts: self.options.clone(),
                                });
                            }
                        });
                    });
                }
                if sync_on && mirrored_included < 2 {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Mirror at least two included phones to control them together.").size(12.0).color(p.amber));
                }
            });
            ui.add_space(12.0);

            // Quick keys.
            widgets::section(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::heading(ui, "Quick keys");
                widgets::muted(
                    ui,
                    &format!(
                        "Sent to all {} included phones, mirrored or not.",
                        included.len()
                    ),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let any = !included.is_empty();
                    if Btn::secondary("Unlock")
                        .icon(Icon::Lock)
                        .enabled(any)
                        .show(ui)
                        .on_hover_text("Wake, swipe up and enter each phone's saved PIN")
                        .clicked()
                    {
                        cmds.push(WorkerCmd::BroadcastUnlock(included.clone()));
                    }
                    for (label, key) in [
                        ("Wake", "KEYCODE_WAKEUP"),
                        ("Home", "KEYCODE_HOME"),
                        ("Back", "KEYCODE_BACK"),
                        ("Recent apps", "KEYCODE_APP_SWITCH"),
                    ] {
                        if Btn::secondary(label).enabled(any).show(ui).clicked() {
                            cmds.push(WorkerCmd::BroadcastKey {
                                serials: included.clone(),
                                keycode: key.to_string(),
                            });
                        }
                    }
                });
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Tap a button by its text")
                        .font(theme::strong(13.0))
                        .color(p.text),
                );
                widgets::caption(
                    ui,
                    "Finds the label on each phone's screen and taps it, whatever the screen size.",
                );
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.tap_text_input)
                            .hint_text("e.g. Allow, Next, Settings")
                            .desired_width(260.0),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let ok = !included.is_empty() && !self.tap_text_input.trim().is_empty();
                    if (Btn::primary("Tap on all").enabled(ok).show(ui).clicked() || enter) && ok {
                        cmds.push(WorkerCmd::BroadcastClickText {
                            serials: included.clone(),
                            query: self.tap_text_input.trim().to_string(),
                        });
                    }
                });
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Scroll and turn pages")
                        .font(theme::strong(13.0))
                        .color(p.text),
                );
                ui.horizontal_wrapped(|ui| {
                    for (label, dir) in [
                        ("Scroll up", "down"),
                        ("Scroll down", "up"),
                        ("Previous page", "right"),
                        ("Next page", "left"),
                    ] {
                        if Btn::secondary(label)
                            .small()
                            .enabled(!included.is_empty())
                            .show(ui)
                            .clicked()
                        {
                            cmds.push(WorkerCmd::BroadcastScroll {
                                serials: included.clone(),
                                direction: dir.to_string(),
                            });
                        }
                    }
                });
            });
            ui.add_space(12.0);

            // Window shortcuts.
            widgets::section(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::heading(ui, "In a mirror window");
                ui.add_space(4.0);
                egui::Grid::new("shortcuts")
                    .num_columns(2)
                    .spacing([24.0, 6.0])
                    .show(ui, |ui| {
                        for (k, v) in [
                            ("Right-click", "Back"),
                            ("Middle-click", "Home"),
                            ("Alt + S", "Recent apps"),
                            ("Alt + P", "Power button"),
                            (
                                "Alt + O",
                                "Turn the phone's screen off (mirror keeps working)",
                            ),
                            ("Alt + F", "Full screen"),
                            ("Ctrl + V", "Paste your PC clipboard on the phone"),
                            (
                                "Drag a file in",
                                ".apk installs, anything else goes to Downloads",
                            ),
                        ] {
                            ui.label(egui::RichText::new(k).monospace().color(p.text));
                            ui.label(egui::RichText::new(v).color(p.muted));
                            ui.end_row();
                        }
                    });
            });
        });
        if membership_changed {
            self.push_sync_targets();
        }
        for c in cmds {
            self.send(c);
        }
    }

    pub(super) fn settings_page(&mut self, ui: &mut egui::Ui) {
        let p = theme::pal(ui.ctx());
        shell::top_bar(ui, &p, "Settings", |_| {});
        let mut changed = false;
        let mut restart = false;
        let mut theme_changed = false;
        let mut install_tools = false;
        let mut open_shots = false;
        let mut show_guide = false;
        let mut open_data = false;
        let mirroring = self.devices.iter().any(|d| d.mirroring);
        shell::page_body(ui, &p, |ui| {
            // Appearance.
            widgets::section(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::heading(ui, "Appearance");
                ui.add_space(4.0);
                widgets::setting_row(
                    ui,
                    "Theme",
                    "Match Windows follows your Windows light or dark app setting.",
                    |ui| {
                        let items: Vec<(ThemeChoice, &str)> =
                            ThemeChoice::ALL.iter().map(|t| (*t, t.label())).collect();
                        theme_changed = segmented(ui, &p, &mut self.theme_choice, &items);
                        theme_changed
                    },
                );
            });
            ui.add_space(12.0);

            // Mirroring.
            widgets::section(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    widgets::heading(ui, "Mirroring");
                    if mirroring {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            restart = Btn::secondary("Apply to open windows")
                                .icon(Icon::Refresh)
                                .small()
                                .show(ui)
                                .on_hover_text("Reopen every mirror window with these settings")
                                .clicked();
                        });
                    }
                });
                widgets::caption(ui, "Applies to mirror windows you open from now on.");
                ui.add_space(6.0);
                let o = &mut self.options;
                let rows: [(&str, &str, &mut bool); 9] = [
                    (
                        "Keep the phone awake",
                        "Stops the phone from sleeping while it's mirrored.",
                        &mut o.stay_awake,
                    ),
                    (
                        "Turn the phone's screen off",
                        "Saves battery; you still see and control it on the PC.",
                        &mut o.turn_screen_off,
                    ),
                    (
                        "Mute phone sound on the PC",
                        "Don't forward audio to this computer.",
                        &mut o.no_audio,
                    ),
                    ("Keep mirror windows on top", "", &mut o.always_on_top),
                    ("Borderless windows", "", &mut o.borderless),
                    (
                        "Type with your PC keyboard",
                        "Acts as a real keyboard on the phone, even on the lock screen.",
                        &mut o.keyboard_uhid,
                    ),
                    (
                        "Smoother over Wi-Fi",
                        "Caps Wi-Fi mirrors at 1024 px and 4 Mbit/s, without sound, for low lag.",
                        &mut o.wifi_optimize,
                    ),
                    (
                        "Reconnect automatically",
                        "Reopens a mirror that dropped by accident. Windows you close stay closed.",
                        &mut o.auto_reconnect,
                    ),
                    (
                        "Mirror every phone when MirrorPilot starts",
                        "",
                        &mut o.auto_mirror_on_launch,
                    ),
                ];
                for (title, desc, val) in rows {
                    changed |= widgets::setting_row(ui, title, desc, |ui| {
                        widgets::switch(ui, val).changed()
                    });
                    ui.add_space(2.0);
                }
                widgets::hdivider(ui);
                changed |= self.optional_mirror_settings(ui);
                let o = &mut self.options;
                widgets::hdivider(ui);
                changed |= widgets::setting_row(
                    ui,
                    "Picture size",
                    "Smaller is faster over Wi-Fi.",
                    |ui| {
                        let mut c = false;
                        let label = match o.max_size {
                            None => "Full resolution",
                            Some(1280) => "1280 px",
                            Some(1024) => "1024 px",
                            Some(800) => "800 px",
                            Some(_) => "Custom",
                        };
                        egui::ComboBox::from_id_salt("max_size")
                            .selected_text(label)
                            .width(140.0)
                            .show_ui(ui, |ui| {
                                for (v, l) in [
                                    (None, "Full resolution"),
                                    (Some(1280), "1280 px"),
                                    (Some(1024), "1024 px"),
                                    (Some(800), "800 px"),
                                ] {
                                    c |= ui.selectable_value(&mut o.max_size, v, l).changed();
                                }
                            });
                        c
                    },
                );
                changed |= widgets::setting_row(ui, "Frame rate", "", |ui| {
                    let mut c = false;
                    let label = match o.max_fps {
                        None => "Phone default",
                        Some(60) => "60 fps",
                        Some(30) => "30 fps",
                        Some(_) => "Custom",
                    };
                    egui::ComboBox::from_id_salt("max_fps")
                        .selected_text(label)
                        .width(140.0)
                        .show_ui(ui, |ui| {
                            for (v, l) in [
                                (None, "Phone default"),
                                (Some(60), "60 fps"),
                                (Some(30), "30 fps"),
                            ] {
                                c |= ui.selectable_value(&mut o.max_fps, v, l).changed();
                            }
                        });
                    c
                });
            });
            ui.add_space(12.0);

            // Tools.
            widgets::section(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::heading(ui, "Phone tools");
                ui.add_space(4.0);
                for (name, desc, ok) in [
                    (
                        "Android tools (adb)",
                        "Talks to your phones over USB and Wi-Fi.",
                        self.adb_ready,
                    ),
                    (
                        "Screen tool (scrcpy)",
                        "Shows and controls the phone screen.",
                        self.scrcpy_ready,
                    ),
                ] {
                    widgets::setting_row(ui, name, desc, |ui| {
                        if ok {
                            widgets::pill(ui, Tone::Live, "Found");
                        } else {
                            widgets::pill(ui, Tone::Paused, "Missing");
                        }
                        false
                    });
                }
                if !(self.adb_ready && self.scrcpy_ready) {
                    ui.add_space(4.0);
                    install_tools = Btn::primary("Install it for me").show(ui).clicked();
                }
                widgets::hdivider(ui);
                widgets::setting_row(ui, "Screenshots", "Saved to Pictures\\ADB Mirror.", |ui| {
                    open_shots = Btn::secondary("Open folder")
                        .icon(Icon::Folder)
                        .small()
                        .show(ui)
                        .clicked();
                    false
                });
            });
            ui.add_space(12.0);

            // About.
            widgets::section(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(40.0), egui::Sense::hover());
                    icons::paint_mark(ui.painter(), r);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(egui::RichText::new(format!("{} {}", brand::PRODUCT_NAME, env!("CARGO_PKG_VERSION"))).font(theme::strong(14.0)).color(p.text));
                        widgets::muted(ui, brand::TAGLINE);
                    });
                });
                ui.add_space(6.0);
                widgets::caption(ui, &format!("Formerly ADB Mirror — your settings, names, PINs and automations carry over unchanged. Data folder: {}", app_data_dir().display()));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if Btn::secondary("Show the setup guide").small().show(ui).clicked() {
                        show_guide = true;
                    }
                    if Btn::secondary("Open data folder").icon(Icon::Folder).small().show(ui).clicked() {
                        open_data = true;
                    }
                });
            });
        });
        if show_guide {
            self.onboarding = onboarding::Onboarding::new(true);
            self.page = Page::Devices;
        }
        if open_data {
            let _ = std::process::Command::new("explorer.exe")
                .arg(app_data_dir())
                .spawn();
        }
        if changed {
            self.persist_options();
        }
        if restart {
            let opts = self.options.clone();
            self.send(WorkerCmd::StartAll { opts, force: true });
        }
        if theme_changed {
            self.theme_choice.apply(ui.ctx());
        }
        if install_tools {
            match launch_winget_prereq_install() {
                Ok(()) => self.set_toast(
                    true,
                    "Installer opened. MirrorPilot picks the tools up as soon as it finishes.",
                ),
                Err(e) => self.set_toast(false, e),
            }
        }
        if open_shots {
            match open_screenshots_folder() {
                Ok(p) => self.set_toast(true, format!("Opened {}", p.display())),
                Err(e) => self.set_toast(false, e),
            }
        }
    }
}

impl MirrorApp {
    /// What to show (screen / second screen / camera), H.265 and lock-on-close. Each says
    /// when the installed scrcpy is too old for it; those are then left out of new mirrors.
    fn optional_mirror_settings(&mut self, ui: &mut egui::Ui) -> bool {
        use adb_mirror::{
            VideoSource, SCRCPY_FOR_CAMERA, SCRCPY_FOR_H265, SCRCPY_FOR_LOCK_ON_CLOSE,
            SCRCPY_FOR_NEW_DISPLAY,
        };
        let version = self.scrcpy_version;
        let too_old = |need: (u32, u32)| version.is_some_and(|v| v < need);
        let needs = |need: (u32, u32)| format!("Needs scrcpy {}.{} or newer.", need.0, need.1);
        let o = &mut self.options;
        let mut changed = false;

        let (source_desc, source_need) = match o.video_source {
            VideoSource::Screen => ("The phone's own screen.", None),
            VideoSource::NewDisplay => (
                "A second, empty phone screen just for the PC: open apps there while you keep using the phone.",
                Some(SCRCPY_FOR_NEW_DISPLAY),
            ),
            VideoSource::Camera => (
                "The phone's camera (Android 12 or newer). You can't tap or type in this view.",
                Some(SCRCPY_FOR_CAMERA),
            ),
        };
        let source_desc = match source_need {
            Some(n) if too_old(n) => format!("{source_desc} {}", needs(n)),
            _ => source_desc.to_string(),
        };
        changed |= widgets::setting_row(ui, "Show", &source_desc, |ui| {
            let mut c = false;
            let label = |v: VideoSource| match v {
                VideoSource::Screen => "Phone screen",
                VideoSource::NewDisplay => "Second screen",
                VideoSource::Camera => "Camera",
            };
            egui::ComboBox::from_id_salt("video_source")
                .selected_text(label(o.video_source))
                .width(140.0)
                .show_ui(ui, |ui| {
                    for v in [VideoSource::Screen, VideoSource::NewDisplay, VideoSource::Camera] {
                        c |= ui.selectable_value(&mut o.video_source, v, label(v)).changed();
                    }
                });
            c
        });
        ui.add_space(2.0);
        let rows: [(&str, &str, (u32, u32), &mut bool); 2] = [
            (
                "Sharper video (H.265)",
                "Better picture at the same Wi-Fi speed. Turn off if a phone shows a black window.",
                SCRCPY_FOR_H265,
                &mut o.h265,
            ),
            (
                "Lock the phone when its window closes",
                "Turns the phone screen off as you close the mirror.",
                SCRCPY_FOR_LOCK_ON_CLOSE,
                &mut o.lock_on_close,
            ),
        ];
        for (title, desc, need, val) in rows {
            let desc = if too_old(need) {
                format!("{desc} {}", needs(need))
            } else {
                desc.to_string()
            };
            changed |= widgets::setting_row(ui, title, &desc, |ui| widgets::switch(ui, val).changed());
            ui.add_space(2.0);
        }
        changed
    }
}

