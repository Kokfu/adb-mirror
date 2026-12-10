use adb_mirror::{
    adb_connect, adb_disconnect, capture_screenshot, enable_wireless_adb, get_status,
    launch_gui_detached, list_devices, load_config, start_all, start_mirror, stop_all, stop_mirror,
    MirrorOptions,
};
use clap::{Args, Parser, Subcommand};
use serde_json::json;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "adb-mirror",
    version,
    about = "Lightweight multi-device ADB screen mirroring GUI & agent-friendly CLI (powered by scrcpy)"
)]
struct Cli {
    /// Output machine-readable JSON (ideal for AI agents and scripts)
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Launch the lightweight native GUI window (default when no subcommand is given)
    Gui,

    /// List connected ADB devices and their mirroring status
    List,

    /// Show full status: tool paths, connected devices, and active mirror sessions
    Status,

    /// Start mirroring one or more devices concurrently (defaults to all online devices)
    Start(StartArgs),

    /// Stop active mirroring session(s) (defaults to all active sessions)
    Stop {
        /// Specific device serial(s) to stop
        serials: Vec<String>,
        /// Stop all active mirror sessions
        #[arg(long)]
        all: bool,
    },

    /// Connect to a device over Wi-Fi ADB (e.g. 192.168.1.50:5555)
    Connect {
        /// IP or host:port (defaults to port 5555 if omitted)
        address: String,
    },

    /// Disconnect Wi-Fi ADB device(s)
    Disconnect {
        /// Optional host:port (disconnects all TCP devices if omitted)
        address: Option<String>,
    },

    /// Switch a USB-connected device to wireless ADB (tcpip) and connect automatically
    Wireless {
        /// USB device serial
        serial: String,
        /// TCP port (default: 5555)
        #[arg(long, default_value_t = 5555)]
        port: u16,
    },

    /// Capture a PNG screenshot from a device via ADB
    Screenshot {
        /// Device serial (optional if only one online device is connected)
        serial: Option<String>,
        /// Output PNG file path (defaults to Pictures\ADB Mirror\...)
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
}

#[derive(Args)]
struct StartArgs {
    /// Device serial(s) to mirror (if empty, mirrors all online devices)
    serials: Vec<String>,

    /// Mirror all connected online devices concurrently
    #[arg(long)]
    all: bool,

    /// Restart mirroring if already running for the device
    #[arg(long)]
    force: bool,

    /// Keep scrcpy window(s) always on top
    #[arg(long)]
    always_on_top: bool,

    /// Keep device awake while mirroring over USB
    #[arg(long)]
    stay_awake: bool,

    /// Do not pass --stay-awake (overrides saved config)
    #[arg(long)]
    no_stay_awake: bool,

    /// Turn device physical screen off while mirroring
    #[arg(long)]
    turn_screen_off: bool,

    /// Disable audio forwarding
    #[arg(long)]
    no_audio: bool,

    /// Use borderless scrcpy window
    #[arg(long)]
    borderless: bool,

    /// Limit video max dimension (e.g. 1280, 1024; 0 = native)
    #[arg(long)]
    max_size: Option<u32>,

    /// Limit video FPS (e.g. 60, 30; 0 = default)
    #[arg(long)]
    max_fps: Option<u32>,

    /// Video bit rate (e.g. 8M, 4M)
    #[arg(long)]
    bit_rate: Option<String>,

    /// Extra raw arguments passed straight through to scrcpy
    #[arg(long = "extra")]
    extra_args: Vec<String>,
}

fn build_options(args: &StartArgs) -> MirrorOptions {
    let mut opts = load_config();
    if args.always_on_top {
        opts.always_on_top = true;
    }
    if args.stay_awake {
        opts.stay_awake = true;
    }
    if args.no_stay_awake {
        opts.stay_awake = false;
    }
    if args.turn_screen_off {
        opts.turn_screen_off = true;
    }
    if args.no_audio {
        opts.no_audio = true;
    }
    if args.borderless {
        opts.borderless = true;
    }
    if let Some(sz) = args.max_size {
        opts.max_size = if sz == 0 { None } else { Some(sz) };
    }
    if let Some(fps) = args.max_fps {
        opts.max_fps = if fps == 0 { None } else { Some(fps) };
    }
    if let Some(ref br) = args.bit_rate {
        opts.bit_rate = Some(br.clone());
    }
    if !args.extra_args.is_empty() {
        opts.extra_args.extend(args.extra_args.iter().cloned());
    }
    opts
}

fn print_err(json_mode: bool, msg: &str) -> ExitCode {
    if json_mode {
        println!("{}", json!({ "ok": false, "error": msg }));
    } else {
        eprintln!("Error: {msg}");
    }
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let Some(command) = cli.command else {
        return match launch_gui_detached() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => print_err(cli.json, &e),
        };
    };

    match command {
        Commands::Gui => match launch_gui_detached() {
            Ok(()) => {
                if cli.json {
                    println!("{}", json!({ "ok": true, "message": "Launched GUI" }));
                }
                ExitCode::SUCCESS
            }
            Err(e) => print_err(cli.json, &e),
        },

        Commands::List => match list_devices() {
            Ok(devices) => {
                if cli.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({ "ok": true, "devices": devices }))
                            .unwrap()
                    );
                } else if devices.is_empty() {
                    println!("No ADB devices connected.");
                } else {
                    println!(
                        "{:<24} {:<18} {:<10} {:<12} {:<10}",
                        "SERIAL", "MODEL", "TRANSPORT", "STATE", "MIRROR"
                    );
                    for d in &devices {
                        let mirror_col = match d.mirror_pid {
                            Some(pid) => format!("PID {pid}"),
                            None => "-".to_string(),
                        };
                        println!(
                            "{:<24} {:<18} {:<10} {:<12} {:<10}",
                            d.serial,
                            d.display_name(),
                            d.transport.label(),
                            d.state,
                            mirror_col
                        );
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => print_err(cli.json, &e),
        },

        Commands::Status => match get_status() {
            Ok(report) => {
                if cli.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({ "ok": true, "status": report }))
                            .unwrap()
                    );
                } else {
                    println!(
                        "ADB:    {}",
                        report.adb_path.as_deref().unwrap_or("NOT FOUND")
                    );
                    println!(
                        "scrcpy: {}",
                        report.scrcpy_path.as_deref().unwrap_or("NOT FOUND")
                    );
                    println!(
                        "Devices: {} total, {} online | Active mirrors: {}",
                        report.devices.len(),
                        report.devices.iter().filter(|d| d.online).count(),
                        report.sessions.len()
                    );
                    for s in &report.sessions {
                        println!(
                            "  - {} [PID {}] ({})",
                            s.window_title, s.pid, s.log_path
                        );
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => print_err(cli.json, &e),
        },

        Commands::Start(args) => {
            let opts = build_options(&args);
            let run_all = args.all || args.serials.is_empty();
            let results = if run_all {
                match start_all(&opts, args.force) {
                    Ok(r) => r,
                    Err(e) => return print_err(cli.json, &e),
                }
            } else {
                let devices = list_devices().unwrap_or_default();
                let mut res = Vec::new();
                for serial in &args.serials {
                    let model = devices
                        .iter()
                        .find(|d| &d.serial == serial)
                        .and_then(|d| d.model.as_deref());
                    match start_mirror(serial, model, &opts, args.force) {
                        Ok(r) => res.push(r),
                        Err(e) => res.push(adb_mirror::StartResult {
                            serial: serial.clone(),
                            started: false,
                            already_running: false,
                            pid: None,
                            message: e,
                            log_path: None,
                        }),
                    }
                }
                res
            };

            let any_failed = results.iter().any(|r| !r.started && !r.already_running);
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "ok": !any_failed,
                        "results": results
                    }))
                    .unwrap()
                );
            } else if results.is_empty() {
                println!("No online ADB devices to mirror.");
            } else {
                for r in &results {
                    println!("{}", r.message);
                }
            }

            if any_failed {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }

        Commands::Stop { serials, all } => {
            let run_all = all || serials.is_empty();
            let results = if run_all {
                match stop_all() {
                    Ok(r) => r,
                    Err(e) => return print_err(cli.json, &e),
                }
            } else {
                let mut res = Vec::new();
                for serial in &serials {
                    match stop_mirror(serial) {
                        Ok(r) => res.push(r),
                        Err(e) => res.push(adb_mirror::StopResult {
                            serial: serial.clone(),
                            stopped: false,
                            pid: None,
                            message: e,
                        }),
                    }
                }
                res
            };

            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "ok": true,
                        "results": results
                    }))
                    .unwrap()
                );
            } else if results.is_empty() {
                println!("No active mirror sessions.");
            } else {
                for r in &results {
                    println!("{}", r.message);
                }
            }
            ExitCode::SUCCESS
        }

        Commands::Connect { address } => match adb_connect(&address) {
            Ok(msg) => {
                if cli.json {
                    println!("{}", json!({ "ok": true, "message": msg }));
                } else {
                    println!("{msg}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => print_err(cli.json, &e),
        },

        Commands::Disconnect { address } => match adb_disconnect(address.as_deref()) {
            Ok(msg) => {
                if cli.json {
                    println!("{}", json!({ "ok": true, "message": msg }));
                } else {
                    println!("{msg}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => print_err(cli.json, &e),
        },

        Commands::Wireless { serial, port } => match enable_wireless_adb(&serial, port) {
            Ok(target) => {
                if cli.json {
                    println!(
                        "{}",
                        json!({ "ok": true, "serial": serial, "wifi_address": target })
                    );
                } else {
                    println!("Connected wirelessly at {target}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => print_err(cli.json, &e),
        },

        Commands::Screenshot { serial, out } => {
            let resolved_serial = match serial {
                Some(s) => s,
                None => match list_devices() {
                    Ok(devs) => {
                        let online: Vec<_> = devs.into_iter().filter(|d| d.online).collect();
                        if online.len() == 1 {
                            online[0].serial.clone()
                        } else if online.is_empty() {
                            return print_err(cli.json, "No online ADB devices found.");
                        } else {
                            return print_err(
                                cli.json,
                                "Multiple online devices connected; please specify <serial>.",
                            );
                        }
                    }
                    Err(e) => return print_err(cli.json, &e),
                },
            };

            match capture_screenshot(&resolved_serial, out.as_deref()) {
                Ok(path) => {
                    if cli.json {
                        println!(
                            "{}",
                            json!({
                                "ok": true,
                                "serial": resolved_serial,
                                "path": path.display().to_string()
                            })
                        );
                    } else {
                        println!("Saved screenshot to {}", path.display());
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => print_err(cli.json, &e),
            }
        }
    }
}
