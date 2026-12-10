//! No-code visual automation engine for multi-device workflows.
//!
//! Stores user automations as clean JSON in `%LOCALAPPDATA%\adb-mirror\automations.json`,
//! ships with beginner-friendly starter templates, and executes step-by-step across all
//! target devices concurrently with live progress reporting and instant cancellation.

use crate::{
    app_data_dir, atomic_write, broadcast_click_text, broadcast_keyevent, broadcast_launch_app,
    broadcast_open_url, broadcast_scroll, broadcast_swipe_normalized, broadcast_tap_normalized,
    broadcast_text, broadcast_wait_text, capture_screenshot, find_adb, new_hidden_command,
    BroadcastResult,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AutomationStep {
    OpenUrl {
        url: String,
        #[serde(default)]
        browser: String,
    },
    LaunchApp {
        package: String,
    },
    TapText {
        query: String,
        #[serde(default)]
        exact: bool,
    },
    WaitText {
        query: String,
        #[serde(default = "default_wait_timeout")]
        timeout_secs: u64,
    },
    Scroll {
        /// "up" (scroll down feed), "down" (scroll up feed), "left" (next page), "right" (prev page)
        direction: String,
    },
    TapPos {
        nx: f32,
        ny: f32,
    },
    SwipePos {
        nx1: f32,
        ny1: f32,
        nx2: f32,
        ny2: f32,
        #[serde(default = "default_swipe_ms")]
        duration_ms: u32,
    },
    TypeText {
        text: String,
    },
    PressKey {
        /// e.g. HOME, BACK, ENTER, WAKEUP, APP_SWITCH, VOLUME_UP, VOLUME_DOWN
        keycode: String,
    },
    Wait {
        ms: u64,
    },
    Screenshot,
}

fn default_wait_timeout() -> u64 {
    12
}

fn default_swipe_ms() -> u32 {
    260
}

impl AutomationStep {
    pub fn kind_label(&self) -> &'static str {
        match self {
            AutomationStep::OpenUrl { .. } => "Open Website",
            AutomationStep::LaunchApp { .. } => "Open App / Game",
            AutomationStep::TapText { .. } => "Tap by Text",
            AutomationStep::WaitText { .. } => "Wait for Text",
            AutomationStep::Scroll { .. } => "Scroll / Page",
            AutomationStep::TapPos { .. } => "Tap Screen %",
            AutomationStep::SwipePos { .. } => "Swipe Screen %",
            AutomationStep::TypeText { .. } => "Type Text",
            AutomationStep::PressKey { .. } => "Press Button",
            AutomationStep::Wait { .. } => "Wait / Pause",
            AutomationStep::Screenshot => "Take Screenshot",
        }
    }

    pub fn summary(&self) -> String {
        match self {
            AutomationStep::OpenUrl { url, browser } => {
                if browser.trim().is_empty() {
                    format!("Open {url}")
                } else {
                    format!("Open {url} in {browser}")
                }
            }
            AutomationStep::LaunchApp { package } => format!("Launch {package}"),
            AutomationStep::TapText { query, .. } => format!("Tap '{query}'"),
            AutomationStep::WaitText {
                query,
                timeout_secs,
            } => format!("Wait for '{query}' (max {timeout_secs}s)"),
            AutomationStep::Scroll { direction } => match direction.as_str() {
                "up" => "Scroll Down (feed)".to_string(),
                "down" => "Scroll Up (feed)".to_string(),
                "left" => "Next Page (→)".to_string(),
                "right" => "Previous Page (←)".to_string(),
                other => format!("Scroll {other}"),
            },
            AutomationStep::TapPos { nx, ny } => {
                format!("Tap ({:.0}%, {:.0}%)", nx * 100.0, ny * 100.0)
            }
            AutomationStep::SwipePos {
                nx1,
                ny1,
                nx2,
                ny2,
                duration_ms,
            } => format!(
                "Swipe ({:.0}%,{:.0}%) → ({:.0}%,{:.0}%) in {duration_ms}ms",
                nx1 * 100.0,
                ny1 * 100.0,
                nx2 * 100.0,
                ny2 * 100.0
            ),
            AutomationStep::TypeText { text } => format!("Type \"{text}\""),
            AutomationStep::PressKey { keycode } => format!("Press {keycode}"),
            AutomationStep::Wait { ms } => {
                if *ms >= 1000 && ms % 100 == 0 {
                    format!("Wait {:.1}s", *ms as f64 / 1000.0)
                } else {
                    format!("Wait {ms}ms")
                }
            }
            AutomationStep::Screenshot => "Take Screenshot on all devices".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Automation {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_repeat")]
    pub repeat: u32,
    pub steps: Vec<AutomationStep>,
}

fn default_repeat() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AutomationStore {
    pub automations: Vec<Automation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepExecutionReport {
    pub loop_index: u32,
    pub step_index: usize,
    pub step_summary: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunReport {
    pub automation_name: String,
    pub completed: bool,
    pub cancelled: bool,
    pub steps_executed: usize,
    pub logs: Vec<StepExecutionReport>,
}

pub fn automations_path() -> PathBuf {
    app_data_dir().join("automations.json")
}

pub fn default_starter_automations() -> Vec<Automation> {
    vec![
        Automation {
            id: "template-browse-rust".to_string(),
            name: "Browse Website & Scroll".to_string(),
            description: "Opens Wikipedia in Chrome on all phones, waits for load, scrolls smoothly, and saves screenshots.".to_string(),
            repeat: 1,
            steps: vec![
                AutomationStep::PressKey {
                    keycode: "WAKEUP".to_string(),
                },
                AutomationStep::OpenUrl {
                    url: "https://en.m.wikipedia.org/wiki/Rust_(programming_language)".to_string(),
                    browser: "chrome".to_string(),
                },
                AutomationStep::WaitText {
                    query: "Rust".to_string(),
                    timeout_secs: 15,
                },
                AutomationStep::Scroll {
                    direction: "up".to_string(),
                },
                AutomationStep::Wait { ms: 800 },
                AutomationStep::Scroll {
                    direction: "up".to_string(),
                },
                AutomationStep::Wait { ms: 800 },
                AutomationStep::Scroll {
                    direction: "down".to_string(),
                },
                AutomationStep::Wait { ms: 600 },
                AutomationStep::Screenshot,
            ],
        },
        Automation {
            id: "template-open-chrome-search".to_string(),
            name: "Open Google & Screenshot".to_string(),
            description: "Opens Google in Chrome across all checked phones, pauses, and captures screenshots.".to_string(),
            repeat: 1,
            steps: vec![
                AutomationStep::PressKey {
                    keycode: "WAKEUP".to_string(),
                },
                AutomationStep::OpenUrl {
                    url: "https://www.google.com".to_string(),
                    browser: "chrome".to_string(),
                },
                AutomationStep::Wait { ms: 2500 },
                AutomationStep::Screenshot,
            ],
        },
        Automation {
            id: "template-home-reset".to_string(),
            name: "Clean Return Home".to_string(),
            description: "Wakes all phones, returns to Home screen, and flips cleanly to Page 2 and back.".to_string(),
            repeat: 1,
            steps: vec![
                AutomationStep::PressKey {
                    keycode: "WAKEUP".to_string(),
                },
                AutomationStep::PressKey {
                    keycode: "HOME".to_string(),
                },
                AutomationStep::Wait { ms: 700 },
                AutomationStep::Scroll {
                    direction: "left".to_string(),
                },
                AutomationStep::Wait { ms: 700 },
                AutomationStep::Scroll {
                    direction: "right".to_string(),
                },
            ],
        },
    ]
}

pub fn load_automations() -> Vec<Automation> {
    let path = automations_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(store) = serde_json::from_str::<AutomationStore>(&raw) {
            return store.automations;
        }
    }
    let starters = default_starter_automations();
    let _ = save_automations(&starters);
    starters
}

pub fn save_automations(list: &[Automation]) -> Result<(), String> {
    let store = AutomationStore {
        automations: list.to_vec(),
    };
    let json = serde_json::to_string_pretty(&store).map_err(|e| e.to_string())?;
    atomic_write(&automations_path(), json.as_bytes())
}

/// Lists user-installed third-party packages (plus Chrome/Settings) from a connected device
/// so non-coders can pick apps/games from a dropdown instead of memorizing package IDs.
pub fn list_device_packages(serial: &str) -> Result<Vec<String>, String> {
    let adb = find_adb().ok_or_else(|| "adb not found".to_string())?;
    let out = new_hidden_command(&adb)
        .args(["-s", serial, "shell", "pm", "list", "packages", "-3"])
        .output()
        .map_err(|e| format!("Failed to list packages: {e}"))?;
    let mut pkgs: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.trim().strip_prefix("package:"))
        .map(str::to_string)
        .collect();
    for common in ["com.android.chrome", "com.android.settings"] {
        if !pkgs.iter().any(|p| p == common) {
            pkgs.push(common.to_string());
        }
    }
    pkgs.sort();
    Ok(pkgs)
}

fn summarize_broadcast(results: Result<Vec<BroadcastResult>, String>) -> (bool, String) {
    match results {
        Ok(list) => {
            let ok_cnt = list.iter().filter(|r| r.ok).count();
            let total = list.len();
            let errs: Vec<String> = list
                .iter()
                .filter(|r| !r.ok)
                .map(|r| format!("{}: {}", r.serial, r.message))
                .collect();
            if errs.is_empty() {
                (true, format!("OK on {ok_cnt}/{total} device(s)"))
            } else {
                (
                    ok_cnt > 0,
                    format!("OK {ok_cnt}/{total} ({})", errs.join("; ")),
                )
            }
        }
        Err(e) => (false, e),
    }
}

pub fn execute_step(serials: &[String], step: &AutomationStep) -> (bool, String) {
    match step {
        AutomationStep::OpenUrl { url, browser } => {
            let pkg = if browser.trim().is_empty() {
                None
            } else {
                Some(browser.as_str())
            };
            summarize_broadcast(broadcast_open_url(serials, url, pkg))
        }
        AutomationStep::LaunchApp { package } => {
            summarize_broadcast(broadcast_launch_app(serials, package))
        }
        AutomationStep::TapText { query, exact } => {
            summarize_broadcast(broadcast_click_text(serials, query, *exact))
        }
        AutomationStep::WaitText {
            query,
            timeout_secs,
        } => summarize_broadcast(broadcast_wait_text(serials, query, false, *timeout_secs)),
        AutomationStep::Scroll { direction } => {
            summarize_broadcast(broadcast_scroll(serials, direction, false))
        }
        AutomationStep::TapPos { nx, ny } => {
            summarize_broadcast(broadcast_tap_normalized(serials, *nx, *ny, false))
        }
        AutomationStep::SwipePos {
            nx1,
            ny1,
            nx2,
            ny2,
            duration_ms,
        } => summarize_broadcast(broadcast_swipe_normalized(
            serials,
            *nx1,
            *ny1,
            *nx2,
            *ny2,
            *duration_ms,
            false,
        )),
        AutomationStep::TypeText { text } => summarize_broadcast(broadcast_text(serials, text)),
        AutomationStep::PressKey { keycode } => {
            summarize_broadcast(broadcast_keyevent(serials, keycode))
        }
        AutomationStep::Wait { ms } => {
            thread::sleep(Duration::from_millis(*ms));
            (true, format!("Waited {ms}ms"))
        }
        AutomationStep::Screenshot => {
            let mut ok_cnt = 0usize;
            for serial in serials {
                if capture_screenshot(serial, None).is_ok() {
                    ok_cnt += 1;
                }
            }
            (
                ok_cnt == serials.len(),
                format!("Saved screenshots for {ok_cnt}/{} device(s)", serials.len()),
            )
        }
    }
}

pub fn run_automation<F>(
    automation: &Automation,
    serials: &[String],
    repeat_override: Option<u32>,
    cancel_flag: &Arc<AtomicBool>,
    mut on_progress: F,
) -> RunReport
where
    F: FnMut(u32, usize, &str, Option<&StepExecutionReport>),
{
    let total_loops = repeat_override.unwrap_or(automation.repeat).max(1);
    let mut logs = Vec::new();
    let mut cancelled = false;

    'outer: for loop_idx in 1..=total_loops {
        for (step_idx, step) in automation.steps.iter().enumerate() {
            if cancel_flag.load(Ordering::Relaxed) {
                cancelled = true;
                break 'outer;
            }
            let summary = step.summary();
            on_progress(loop_idx, step_idx, &summary, None);

            // Make Wait steps interruptible every 100ms so clicking Stop responds immediately
            let (ok, detail) = match step {
                AutomationStep::Wait { ms } => {
                    let mut remaining = *ms;
                    while remaining > 0 {
                        if cancel_flag.load(Ordering::Relaxed) {
                            cancelled = true;
                            break 'outer;
                        }
                        let chunk = remaining.min(100);
                        thread::sleep(Duration::from_millis(chunk));
                        remaining -= chunk;
                    }
                    (true, format!("Waited {ms}ms"))
                }
                other => execute_step(serials, other),
            };

            let report = StepExecutionReport {
                loop_index: loop_idx,
                step_index: step_idx,
                step_summary: summary.clone(),
                ok,
                detail,
            };
            on_progress(loop_idx, step_idx, &summary, Some(&report));
            logs.push(report);
        }
    }

    RunReport {
        automation_name: automation.name.clone(),
        completed: !cancelled,
        cancelled,
        steps_executed: logs.len(),
        logs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_automation_roundtrip_json() {
        let starters = default_starter_automations();
        assert_eq!(starters.len(), 3);
        let store = AutomationStore {
            automations: starters,
        };
        let json = serde_json::to_string_pretty(&store).unwrap();
        let parsed: AutomationStore = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.automations.len(), 3);
        assert_eq!(parsed.automations[0].name, "Browse Website & Scroll");
    }

    #[test]
    fn test_step_summaries() {
        let s = AutomationStep::TapPos { nx: 0.5, ny: 0.25 };
        assert_eq!(s.summary(), "Tap (50%, 25%)");
        let w = AutomationStep::Wait { ms: 1500 };
        assert_eq!(w.summary(), "Wait 1.5s");
    }
}
