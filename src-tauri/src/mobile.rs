//! What a phone needs instead of hotkeys and windows: a block that survives
//! Android freezing or killing the app, and an alarm that announces its end.
use crate::settings::Action;
use crate::timer::Timer;
use crate::{core, now};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::plugin::PermissionState;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::{NotificationExt, Schedule};

const DONE: i32 = 1;

/// A running block on disk. `booted_at` tells whether the clock its times refer
/// to, which counts from boot, is still the same one.
#[derive(Serialize, Deserialize)]
struct Saved {
    booted_at: u64,
    timer: Timer,
}

struct Mobile {
    path: PathBuf,
    alarms: Sender<Alarm>,
    /// What the file and the alarm currently reflect.
    synced: Option<(Duration, bool)>,
    hidden: bool,
}

enum Alarm {
    In(Duration),
    Cancel,
}

fn booted_at() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().saturating_sub(now()).as_secs()
}

/// The block that was running when the app was killed, if the phone has not restarted since.
fn restore(path: &PathBuf) -> Option<Timer> {
    let saved: Saved = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
    // Network time corrections move this by seconds, a restart by much more.
    (saved.booted_at.abs_diff(booted_at()) < 30).then_some(saved.timer)
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let path = app.path().app_data_dir()?.join("running.json");
    if let Some(timer) = restore(&path) {
        core(app).timer = timer;
    }
    // Plugin calls wait for Android's main thread, so they can't be made from ours.
    let (alarms, requests) = channel();
    let app2 = app.clone();
    std::thread::spawn(move || {
        for request in requests {
            let _ = set_alarm(&app2, request);
        }
    });
    app.manage(Mutex::new(Mobile { path, alarms, synced: None, hidden: false }));
    Ok(())
}

fn set_alarm(app: &AppHandle, request: Alarm) -> tauri_plugin_notification::Result<()> {
    let notifications = app.notification();
    let Alarm::In(wait) = request else {
        notifications.cancel(vec![DONE])?;
        return notifications.remove_active(vec![DONE]);
    };
    // Worked out before the permission dialog, which can stay open for a while.
    let date = time::OffsetDateTime::now_utc() + wait;
    if notifications.permission_state()? != PermissionState::Granted {
        notifications.request_permission()?;
    }
    notifications
        .builder()
        .id(DONE)
        .title("Block complete")
        .body("Rest a few minutes before the next one.")
        .auto_cancel()
        .schedule(Schedule::At { date, repeating: false, allow_while_idle: true })
        .show()
}

/// Brings the saved block and the alarm in line with the timer.
pub fn after_transition(app: &AppHandle) {
    let (state, saved) = {
        let c = core(app);
        let state = c.timer.ends_at().map(|end| (end, c.timer.in_safeguard()));
        (state, serde_json::to_string(&Saved { booted_at: booted_at(), timer: c.timer.clone() }))
    };
    let mobile = app.state::<Mutex<Mobile>>();
    let mut m = mobile.lock().unwrap();
    if m.synced == state {
        return;
    }
    m.synced = state;
    let saved = match (state, saved) {
        (Some(_), Ok(text)) => fs::write(&m.path, text),
        _ => fs::remove_file(&m.path),
    };
    if let Err(e) = saved {
        eprintln!("running block not saved: {e}");
    }
    let request = match state {
        // A second late, so that an app on screen finishes the block first and cancels it.
        Some((end, false)) => Alarm::In(end.saturating_sub(now()) + Duration::from_secs(1)),
        // The block just ended out of sight: this is what the alarm is for.
        None if m.hidden => return,
        _ => Alarm::Cancel,
    };
    let _ = m.alarms.send(request);
}

/// The page reports when it goes to the background and comes back.
#[tauri::command]
pub fn set_hidden(app: AppHandle, hidden: bool) {
    let mobile = app.state::<Mutex<Mobile>>();
    let mut m = mobile.lock().unwrap();
    m.hidden = hidden;
    if !hidden && m.synced.is_none() {
        let _ = m.alarms.send(Alarm::Cancel);
    }
}

/// Windows, pinning and hotkeys don't exist here; the page shows the dashboard itself.
pub fn run_action(_app: &AppHandle, _action: Action) {}

pub fn settings_changed(_app: &AppHandle) {}
