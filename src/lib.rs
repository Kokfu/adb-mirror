use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    Usb,
    Wifi,
    Emulator,
}

impl Transport {
    pub fn label(&self) -> &'static str {
        match self {
            Transport::Usb => "USB",
            Transport::Wifi => "Wi-Fi",
            Transport::Emulator => "Emulator",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub serial: String,
    pub state: String,
    pub online: bool,
    pub model: Option<String>,
    pub product: Option<String>,
    pub device_name: Option<String>,
    pub transport_id: Option<String>,
    pub transport: Transport,
    pub android_version: Option<String>,
    pub mirroring: bool,
    pub mirror_pid: Option<u32>,
}

impl DeviceInfo {
    pub fn display_name(&self) -> String {
        if let Some(ref m) = self.model {
            if !m.is_empty() {
                return m.clone();
            }
        }
        self.serial.clone()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorOptions {
    pub always_on_top: bool,
    pub stay_awake: bool,
    pub turn_screen_off: bool,
    pub no_audio: bool,
    pub borderless: bool,
    pub max_size: Option<u32>,
    pub max_fps: Option<u32>,
    pub bit_rate: Option<String>,
    #[serde(default)]
    pub auto_mirror_on_launch: bool,
    #[serde(default)]
    pub extra_args: Vec<String>,
}

impl Default for MirrorOptions {
    fn default() -> Self {
        Self {
            always_on_top: false,
            stay_awake: true,
            turn_screen_off: false,
            no_audio: false,
            borderless: false,
            max_size: None,
            max_fps: Some(60),
            bit_rate: None,
            auto_mirror_on_launch: false,
            extra_args: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorSession {
    pub serial: String,
    pub model: Option<String>,
    pub pid: u32,
    pub started_at_unix: u64,
    pub window_title: String,
    pub log_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SessionStore {
    sessions: HashMap<String, MirrorSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartResult {
    pub serial: String,
    pub started: bool,
    pub already_running: bool,
    pub pid: Option<u32>,
    pub message: String,
    pub log_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StopResult {
    pub serial: String,
    pub stopped: bool,
    pub pid: Option<u32>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusReport {
    pub adb_path: Option<String>,
    pub scrcpy_path: Option<String>,
    pub devices: Vec<DeviceInfo>,
    pub sessions: Vec<MirrorSession>,
}

pub fn app_data_dir() -> PathBuf {
    if let Ok(local) = env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local).join("adb-mirror");
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    let dir = env::temp_dir().join("adb-mirror");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn logs_dir() -> PathBuf {
    let dir = app_data_dir().join("logs");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    app_data_dir().join("config.json")
}

pub fn sessions_path() -> PathBuf {
    app_data_dir().join("sessions.json")
}

pub fn load_config() -> MirrorOptions {
    fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(opts: &MirrorOptions) -> Result<(), String> {
    let json = serde_json::to_string_pretty(opts).map_err(|e| e.to_string())?;
    atomic_write(&config_path(), json.as_bytes())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, path).is_err() {
        // Fallback if target is briefly locked on Windows
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })?;
    }
    Ok(())
}

fn new_hidden_command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn search_in_path(exe_name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn search_winget_packages(prefix: &str, exe_name: &str) -> Option<PathBuf> {
    let local = env::var("LOCALAPPDATA").ok()?;
    let pkg_root = PathBuf::from(local)
        .join("Microsoft")
        .join("WinGet")
        .join("Packages");
    let entries = fs::read_dir(pkg_root).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.to_ascii_lowercase().starts_with(&prefix.to_ascii_lowercase()) {
            continue;
        }
        let path = entry.path();
        let direct = path.join(exe_name);
        if direct.is_file() {
            return Some(direct);
        }
        if let Ok(sub_entries) = fs::read_dir(&path) {
            for sub in sub_entries.flatten() {
                let candidate = sub.path().join(exe_name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

pub fn find_scrcpy() -> Option<PathBuf> {
    if let Ok(custom) = env::var("SCRCPY_PATH") {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p);
        }
    }
    let exe = if cfg!(windows) { "scrcpy.exe" } else { "scrcpy" };
    if let Some(p) = search_in_path(exe) {
        return Some(p);
    }
    if cfg!(windows) {
        if let Some(p) = search_winget_packages("Genymobile.scrcpy", exe) {
            return Some(p);
        }
    }
    None
}

pub fn find_adb() -> Option<PathBuf> {
    if let Ok(custom) = env::var("ADB_PATH") {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p);
        }
    }
    let exe = if cfg!(windows) { "adb.exe" } else { "adb" };
    if let Some(p) = search_in_path(exe) {
        return Some(p);
    }
    if cfg!(windows) {
        if let Some(p) = search_winget_packages("Google.PlatformTools", exe) {
            return Some(p);
        }
        // Fallback: scrcpy bundles adb.exe alongside scrcpy.exe
        if let Some(scrcpy) = find_scrcpy() {
            if let Some(parent) = scrcpy.parent() {
                let bundled = parent.join(exe);
                if bundled.is_file() {
                    return Some(bundled);
                }
            }
        }
    }
    None
}

#[cfg(windows)]
pub fn is_scrcpy_pid_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    const STILL_ACTIVE: u32 = 259;

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut exit_code: u32 = 0;
        let ok = GetExitCodeProcess(handle, &mut exit_code);
        if ok == 0 || exit_code != STILL_ACTIVE {
            CloseHandle(handle);
            return false;
        }
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let name_ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if name_ok == 0 {
            return true;
        }
        let image = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
        image.contains("scrcpy")
    }
}

#[cfg(not(windows))]
pub fn is_scrcpy_pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(windows)]
fn terminate_scrcpy_pid(pid: u32) -> Result<(), String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };

    if !is_scrcpy_pid_alive(pid) {
        return Ok(());
    }
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return Err(format!("Could not open process {pid}"));
        }
        let res = TerminateProcess(handle, 0);
        CloseHandle(handle);
        if res == 0 {
            return Err(format!("Failed to terminate process {pid}"));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn terminate_scrcpy_pid(pid: u32) -> Result<(), String> {
    let _ = Command::new("kill").arg(pid.to_string()).status();
    Ok(())
}

fn load_sessions_pruned() -> SessionStore {
    let mut store: SessionStore = fs::read_to_string(sessions_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let before = store.sessions.len();
    store
        .sessions
        .retain(|_, session| is_scrcpy_pid_alive(session.pid));
    if store.sessions.len() != before {
        let _ = save_sessions(&store);
    }
    store
}

fn save_sessions(store: &SessionStore) -> Result<(), String> {
    let json = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    atomic_write(&sessions_path(), json.as_bytes())
}

pub fn active_sessions() -> Vec<MirrorSession> {
    let mut list: Vec<MirrorSession> = load_sessions_pruned().sessions.into_values().collect();
    list.sort_by_key(|s| s.started_at_unix);
    list
}

fn android_version_cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn query_android_version(adb: &Path, serial: &str) -> Option<String> {
    if let Ok(guard) = android_version_cache().lock() {
        if let Some(cached) = guard.get(serial) {
            return cached.clone();
        }
    }

    let output = new_hidden_command(adb)
        .args(["-s", serial, "shell", "getprop", "ro.build.version.release"])
        .output()
        .ok();

    let version = output.and_then(|out| {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    });

    if let Ok(mut guard) = android_version_cache().lock() {
        guard.insert(serial.to_string(), version.clone());
    }
    version
}

fn infer_transport(serial: &str) -> Transport {
    if serial.starts_with("emulator-") {
        Transport::Emulator
    } else if serial.contains(':') || serial.contains("_adb-tls-connect") {
        Transport::Wifi
    } else {
        Transport::Usb
    }
}

pub fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    let adb = find_adb().ok_or_else(|| {
        "adb executable not found in PATH or WinGet packages. Please install Android Platform Tools."
            .to_string()
    })?;

    let output = new_hidden_command(&adb)
        .args(["devices", "-l"])
        .output()
        .map_err(|e| format!("Failed to run adb: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "adb devices failed".to_string()
        } else {
            stderr
        });
    }

    let sessions = load_sessions_pruned().sessions;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut devices = Vec::new();

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with("List of devices")
            || line.starts_with('*')
        {
            continue;
        }
        let mut parts = line.split_whitespace();
        let serial = match parts.next() {
            Some(s) => s.to_string(),
            None => continue,
        };
        let state = match parts.next() {
            Some(s) => s.to_string(),
            None => continue,
        };

        let mut model = None;
        let mut product = None;
        let mut device_name = None;
        let mut transport_id = None;

        for token in parts {
            if let Some(val) = token.strip_prefix("model:") {
                model = Some(val.replace('_', " "));
            } else if let Some(val) = token.strip_prefix("product:") {
                product = Some(val.to_string());
            } else if let Some(val) = token.strip_prefix("device:") {
                device_name = Some(val.to_string());
            } else if let Some(val) = token.strip_prefix("transport_id:") {
                transport_id = Some(val.to_string());
            }
        }

        let online = state == "device";
        let mirror_pid = sessions.get(&serial).map(|s| s.pid);
        let transport = infer_transport(&serial);

        devices.push(DeviceInfo {
            serial,
            state,
            online,
            model,
            product,
            device_name,
            transport_id,
            transport,
            android_version: None,
            mirroring: mirror_pid.is_some(),
            mirror_pid,
        });
    }

    // Fetch Android versions in parallel for online devices not yet cached
    let handles: Vec<_> = devices
        .iter()
        .enumerate()
        .filter(|(_, d)| d.online)
        .map(|(idx, d)| {
            let adb_clone = adb.clone();
            let serial_clone = d.serial.clone();
            thread::spawn(move || (idx, query_android_version(&adb_clone, &serial_clone)))
        })
        .collect();

    for handle in handles {
        if let Ok((idx, ver)) = handle.join() {
            if let Some(dev) = devices.get_mut(idx) {
                dev.android_version = ver;
            }
        }
    }

    Ok(devices)
}

pub fn get_status() -> Result<StatusReport, String> {
    let devices = list_devices()?;
    let sessions = active_sessions();
    Ok(StatusReport {
        adb_path: find_adb().map(|p| p.display().to_string()),
        scrcpy_path: find_scrcpy().map(|p| p.display().to_string()),
        devices,
        sessions,
    })
}

fn sanitize_filename(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn start_mirror(
    serial: &str,
    model: Option<&str>,
    opts: &MirrorOptions,
    force: bool,
) -> Result<StartResult, String> {
    let scrcpy = find_scrcpy().ok_or_else(|| {
        "scrcpy executable not found in PATH or WinGet packages. Install via: winget install Genymobile.scrcpy"
            .to_string()
    })?;

    let mut store = load_sessions_pruned();
    if let Some(existing) = store.sessions.get(serial) {
        if !force {
            return Ok(StartResult {
                serial: serial.to_string(),
                started: false,
                already_running: true,
                pid: Some(existing.pid),
                message: format!("Already mirroring {serial} (PID {})", existing.pid),
                log_path: Some(existing.log_path.clone()),
            });
        } else {
            let _ = terminate_scrcpy_pid(existing.pid);
            store.sessions.remove(serial);
        }
    }

    let slot = store.sessions.len() as u32;
    let window_x = 64 + (slot % 6) * 58;
    let window_y = 54 + (slot % 6) * 42;

    let title = match model {
        Some(m) if !m.is_empty() => format!("{m} [{serial}]"),
        _ => format!("Android [{serial}]"),
    };

    let mut args: Vec<String> = vec![
        "-s".to_string(),
        serial.to_string(),
        "--window-title".to_string(),
        title.clone(),
    ];

    // Stagger windows only if caller didn't override window coordinates in extra_args
    let has_custom_pos = opts
        .extra_args
        .iter()
        .any(|a| a.starts_with("--window-x") || a.starts_with("--window-y"));
    if !has_custom_pos {
        args.push("--window-x".to_string());
        args.push(window_x.to_string());
        args.push("--window-y".to_string());
        args.push(window_y.to_string());
    }

    if opts.always_on_top {
        args.push("--always-on-top".to_string());
    }
    if opts.stay_awake && infer_transport(serial) == Transport::Usb {
        args.push("--stay-awake".to_string());
    }
    if opts.turn_screen_off {
        args.push("--turn-screen-off".to_string());
    }
    if opts.no_audio {
        args.push("--no-audio".to_string());
    }
    if opts.borderless {
        args.push("--window-borderless".to_string());
    }
    if let Some(max_size) = opts.max_size {
        if max_size > 0 {
            args.push("--max-size".to_string());
            args.push(max_size.to_string());
        }
    }
    if let Some(max_fps) = opts.max_fps {
        if max_fps > 0 {
            args.push("--max-fps".to_string());
            args.push(max_fps.to_string());
        }
    }
    if let Some(ref br) = opts.bit_rate {
        let trimmed = br.trim();
        if !trimmed.is_empty() {
            args.push("--video-bit-rate".to_string());
            args.push(trimmed.to_string());
        }
    }
    for extra in &opts.extra_args {
        if !extra.trim().is_empty() {
            args.push(extra.clone());
        }
    }

    let log_file_path = logs_dir().join(format!("{}.log", sanitize_filename(serial)));
    let stdout_file = File::create(&log_file_path)
        .map_err(|e| format!("Failed to create log file: {e}"))?;
    let stderr_file = stdout_file
        .try_clone()
        .map_err(|e| format!("Failed to clone log handle: {e}"))?;

    let mut cmd = new_hidden_command(&scrcpy);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout_file))
        .stderr(Stdio::from(stderr_file));

    // Ensure scrcpy uses the same ADB server we discovered
    if let Some(adb_path) = find_adb() {
        cmd.env("ADB", adb_path);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch scrcpy: {e}"))?;
    let pid = child.id();

    // Brief check to catch immediate startup failures (e.g. bad flag or unauthorized device)
    thread::sleep(Duration::from_millis(180));
    if let Ok(Some(exit_status)) = child.try_wait() {
        let log_content = fs::read_to_string(&log_file_path).unwrap_or_default();
        let last_err = log_content
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("scrcpy exited immediately")
            .to_string();
        return Err(format!("scrcpy exited ({exit_status}): {last_err}"));
    }

    let session = MirrorSession {
        serial: serial.to_string(),
        model: model.map(|s| s.to_string()),
        pid,
        started_at_unix: now_unix(),
        window_title: title,
        log_path: log_file_path.display().to_string(),
    };

    store.sessions.insert(serial.to_string(), session);
    let _ = save_sessions(&store);

    Ok(StartResult {
        serial: serial.to_string(),
        started: true,
        already_running: false,
        pid: Some(pid),
        message: format!("Started mirroring {serial} (PID {pid})"),
        log_path: Some(log_file_path.display().to_string()),
    })
}

pub fn start_all(opts: &MirrorOptions, force: bool) -> Result<Vec<StartResult>, String> {
    let devices = list_devices()?;
    let online: Vec<DeviceInfo> = devices.into_iter().filter(|d| d.online).collect();
    if online.is_empty() {
        return Ok(Vec::new());
    }

    let mut results = Vec::new();
    for dev in online {
        match start_mirror(&dev.serial, dev.model.as_deref(), opts, force) {
            Ok(res) => results.push(res),
            Err(err) => results.push(StartResult {
                serial: dev.serial,
                started: false,
                already_running: false,
                pid: None,
                message: err,
                log_path: None,
            }),
        }
    }
    Ok(results)
}

pub fn stop_mirror(serial: &str) -> Result<StopResult, String> {
    let mut store = load_sessions_pruned();
    match store.sessions.remove(serial) {
        Some(session) => {
            terminate_scrcpy_pid(session.pid)?;
            let _ = save_sessions(&store);
            Ok(StopResult {
                serial: serial.to_string(),
                stopped: true,
                pid: Some(session.pid),
                message: format!("Stopped mirroring {serial} (PID {})", session.pid),
            })
        }
        None => Ok(StopResult {
            serial: serial.to_string(),
            stopped: false,
            pid: None,
            message: format!("No active mirror session for {serial}"),
        }),
    }
}

pub fn stop_all() -> Result<Vec<StopResult>, String> {
    let mut store = load_sessions_pruned();
    let mut results = Vec::new();
    let entries: Vec<(String, MirrorSession)> = store.sessions.drain().collect();
    for (serial, session) in entries {
        match terminate_scrcpy_pid(session.pid) {
            Ok(()) => results.push(StopResult {
                serial: serial.clone(),
                stopped: true,
                pid: Some(session.pid),
                message: format!("Stopped mirroring {serial} (PID {})", session.pid),
            }),
            Err(err) => results.push(StopResult {
                serial,
                stopped: false,
                pid: Some(session.pid),
                message: err,
            }),
        }
    }
    let _ = save_sessions(&store);
    Ok(results)
}

pub fn adb_connect(address: &str) -> Result<String, String> {
    let addr = address.trim();
    if addr.is_empty() {
        return Err("Address cannot be empty (e.g. 192.168.1.50:5555)".to_string());
    }
    let normalized = if addr.contains(':') {
        addr.to_string()
    } else {
        format!("{addr}:5555")
    };
    let adb = find_adb().ok_or_else(|| "adb not found".to_string())?;
    let out = new_hidden_command(&adb)
        .args(["connect", &normalized])
        .output()
        .map_err(|e| format!("Failed to run adb connect: {e}"))?;
    let text = format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout).trim(),
        String::from_utf8_lossy(&out.stderr).trim()
    )
    .trim()
    .to_string();
    let lower = text.to_ascii_lowercase();
    if out.status.success() && (lower.contains("connected") || lower.contains("already connected")) {
        Ok(text)
    } else {
        Err(if text.is_empty() {
            format!("Failed to connect to {normalized}")
        } else {
            text
        })
    }
}

pub fn adb_disconnect(address: Option<&str>) -> Result<String, String> {
    let adb = find_adb().ok_or_else(|| "adb not found".to_string())?;
    let mut cmd = new_hidden_command(&adb);
    cmd.arg("disconnect");
    if let Some(addr) = address {
        if !addr.trim().is_empty() {
            cmd.arg(addr.trim());
        }
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Failed to run adb disconnect: {e}"))?;
    let text = format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout).trim(),
        String::from_utf8_lossy(&out.stderr).trim()
    )
    .trim()
    .to_string();
    if out.status.success() {
        Ok(if text.is_empty() {
            "Disconnected".to_string()
        } else {
            text
        })
    } else {
        Err(text)
    }
}

pub fn enable_wireless_adb(serial: &str, port: u16) -> Result<String, String> {
    let adb = find_adb().ok_or_else(|| "adb not found".to_string())?;

    // Find device Wi-Fi IP first
    let route_out = new_hidden_command(&adb)
        .args(["-s", serial, "shell", "ip", "route"])
        .output()
        .map_err(|e| format!("Failed to query device IP: {e}"))?;
    let route_text = String::from_utf8_lossy(&route_out.stdout);
    let ip = route_text
        .lines()
        .find_map(|line| {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            tokens
                .windows(2)
                .find(|w| w[0] == "src")
                .map(|w| w[1].to_string())
        })
        .ok_or_else(|| "Could not detect device Wi-Fi IP. Make sure Wi-Fi is connected on the device.".to_string())?;

    let tcpip_out = new_hidden_command(&adb)
        .args(["-s", serial, "tcpip", &port.to_string()])
        .output()
        .map_err(|e| format!("Failed to enable tcpip mode: {e}"))?;
    if !tcpip_out.status.success() {
        let err = String::from_utf8_lossy(&tcpip_out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "adb tcpip failed".to_string()
        } else {
            err
        });
    }

    thread::sleep(Duration::from_millis(900));
    let target = format!("{ip}:{port}");
    adb_connect(&target)?;
    Ok(target)
}

pub fn default_screenshot_path(serial: &str) -> PathBuf {
    let base = env::var("USERPROFILE")
        .map(|u| PathBuf::from(u).join("Pictures").join("ADB Mirror"))
        .unwrap_or_else(|_| app_data_dir().join("screenshots"));
    let _ = fs::create_dir_all(&base);
    base.join(format!("{}_{}.png", sanitize_filename(serial), now_unix()))
}

pub fn capture_screenshot(serial: &str, out_path: Option<&Path>) -> Result<PathBuf, String> {
    let adb = find_adb().ok_or_else(|| "adb not found".to_string())?;
    let target = match out_path {
        Some(p) => p.to_path_buf(),
        None => default_screenshot_path(serial),
    };
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let out = new_hidden_command(&adb)
        .args(["-s", serial, "exec-out", "screencap", "-p"])
        .output()
        .map_err(|e| format!("Failed to capture screenshot: {e}"))?;

    if !out.status.success() || out.stdout.len() < 8 {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Screenshot failed for {serial}")
        } else {
            stderr
        });
    }

    fs::write(&target, &out.stdout).map_err(|e| format!("Failed to save screenshot: {e}"))?;
    Ok(target)
}

pub fn launch_gui_detached() -> Result<(), String> {
    let current = env::current_exe().map_err(|e| e.to_string())?;
    let gui_name = if cfg!(windows) {
        "adb-mirror-gui.exe"
    } else {
        "adb-mirror-gui"
    };
    let gui_exe = current
        .parent()
        .map(|p| p.join(gui_name))
        .unwrap_or_else(|| PathBuf::from(gui_name));

    if !gui_exe.is_file() {
        return Err(format!("GUI binary not found at {}", gui_exe.display()));
    }

    let mut cmd = Command::new(&gui_exe);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn()
        .map_err(|e| format!("Failed to launch GUI: {e}"))?;
    Ok(())
}
