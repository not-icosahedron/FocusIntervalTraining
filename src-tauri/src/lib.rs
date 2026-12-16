//! Wires the pure timer to storage, the page and the platform (`desktop.rs` or
//! `mobile.rs`, which offer the same functions).
//!
//! Everything that touches `Core` and the hotkey registry runs on the main
//! thread. The mutex is never held across a Tauri call that may need that thread.
mod db;
mod settings;
mod timer;

#[cfg(desktop)]
#[path = "desktop.rs"]
mod platform;
#[cfg(mobile)]
#[path = "mobile.rs"]
mod platform;

use db::{Db, Stats};
use serde::Serialize;
use settings::{Action, Settings};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_fs::{FsExt, OpenOptions};
use timer::{Event, Snapshot, Timer};

#[derive(Clone, Default, PartialEq, Serialize)]
struct Hotkeys {
    /// Bindings the OS delivers to us. The frontend handles the rest itself
    /// while one of our windows has focus.
    active: BTreeSet<Action>,
    failed: BTreeMap<Action, String>,
    /// Why no system-wide hotkey can work here at all.
    unavailable: Option<String>,
}

/// Everything the windows render, sent whole whenever any of it changes.
#[derive(Clone, PartialEq, Serialize)]
struct View {
    timer: Snapshot,
    completed_today: u32,
    settings: Settings,
    hotkeys: Hotkeys,
    error: Option<String>,
}

struct Core {
    timer: Timer,
    db: Db,
    settings: Settings,
    settings_path: PathBuf,
    hotkeys: Hotkeys,
    hotkeys_paused: bool,
    completed_today: u32,
    error: Option<String>,
    sent: Option<View>,
}

/// Time on a clock that never jumps, from an arbitrary fixed point.
// shortcut: on macOS and Linux this stops while the computer sleeps (on Windows it
// keeps running), use a boot-time clock there too if sleep should count the same everywhere
#[cfg(not(target_os = "android"))]
fn now() -> Duration {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed()
}

/// Time since boot, including sleep: a phone in a pocket must not stop the block.
#[cfg(target_os = "android")]
fn now() -> Duration {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `t` is a valid timespec for the call to fill in.
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) };
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

impl Core {
    fn view(&self) -> View {
        View {
            timer: self.timer.snapshot(now(), self.settings.target_minutes),
            completed_today: self.completed_today,
            settings: self.settings.clone(),
            hotkeys: self.hotkeys.clone(),
            error: self.error.clone(),
        }
    }

    fn record(&mut self, event: Event) {
        self.error = self.db.log(event).err().map(|e| format!("Couldn't save to history: {e}"));
        if let Ok(n) = self.db.completed_today() {
            self.completed_today = n;
        }
    }

    fn apply_settings(&mut self, new: Settings) -> Result<(), String> {
        new.validate()?;
        new.save(&self.settings_path).map_err(|e| format!("Couldn't save settings: {e}"))?;
        self.settings = new;
        Ok(())
    }
}

fn core(app: &AppHandle) -> MutexGuard<'_, Core> {
    app.state::<Mutex<Core>>().inner().lock().unwrap()
}

/// Sends the current view to every window if it differs from the last one.
fn publish(app: &AppHandle) {
    let view = {
        let mut c = core(app);
        let view = c.view();
        if c.sent.as_ref() == Some(&view) {
            return;
        }
        c.sent = Some(view.clone());
        view
    };
    let _ = app.emit("view", view);
}

/// Runs one timer transition with its logging, sound cue and UI update.
fn transition(app: &AppHandle, f: impl FnOnce(&mut Timer, &Settings, Duration) -> Option<Event>) {
    let event = {
        let mut c = core(app);
        let c = &mut *c;
        let event = f(&mut c.timer, &c.settings, now());
        if let Some(event) = event {
            c.record(event);
        }
        event
    };
    publish(app);
    if let Some(event) = event {
        let cue = match event {
            Event::Started => "started",
            Event::Reset { .. } => "reset",
            Event::Completed { .. } => "completed",
            Event::Abandoned { .. } => "abandoned",
        };
        let _ = app.emit("cue", cue);
    }
    platform::after_transition(app);
}

fn run_action(app: &AppHandle, action: Action) {
    match action {
        Action::Restart => transition(app, |t, s, now| {
            t.restart(now, s.safeguard_enabled.then(|| Duration::from_secs(s.safeguard_seconds.into())))
        }),
        Action::Start => transition(app, |t, s, now| t.toggle(now, s.target_minutes)),
        Action::Cancel => transition(app, |t, _, _| {
            t.cancel_safeguard();
            None
        }),
        _ => platform::run_action(app, action),
    }
}

// Commands without `async` run on the main thread.

#[tauri::command]
fn view(app: AppHandle) -> View {
    core(&app).view()
}

#[tauri::command]
fn act(app: AppHandle, action: Action) {
    run_action(&app, action);
}

#[tauri::command]
fn dismiss(app: AppHandle) {
    transition(&app, |t, _, _| {
        t.dismiss();
        None
    });
}

#[tauri::command]
fn set_target(app: AppHandle, minutes: u32) -> Result<(), String> {
    {
        let mut c = core(&app);
        let previous = c.settings.target_minutes;
        if previous == minutes {
            return Ok(());
        }
        let new = Settings { target_minutes: minutes, ..c.settings.clone() };
        c.apply_settings(new)?;
        c.db.log_progression(previous, minutes).map_err(|e| e.to_string())?;
    }
    publish(&app);
    Ok(())
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    {
        let mut c = core(&app);
        // The interval only changes through set_target, which logs it.
        let target_minutes = c.settings.target_minutes;
        c.apply_settings(Settings { target_minutes, ..settings })?;
    }
    after_settings_change(&app);
    Ok(())
}

#[tauri::command]
fn reset_keys(app: AppHandle) -> Result<(), String> {
    {
        let mut c = core(&app);
        let new = Settings { keys: settings::default_keys(), global: settings::default_global(), ..c.settings.clone() };
        c.apply_settings(new)?;
    }
    after_settings_change(&app);
    Ok(())
}

fn after_settings_change(app: &AppHandle) {
    platform::settings_changed(app);
    publish(app);
}

/// Lets the settings page record a combination that is currently a live hotkey.
#[tauri::command]
fn pause_hotkeys(app: AppHandle, paused: bool) {
    core(&app).hotkeys_paused = paused;
    platform::settings_changed(&app);
}

#[tauri::command]
fn stats(app: AppHandle) -> Result<Stats, String> {
    core(&app).db.stats().map_err(|e| e.to_string())
}

/// Returns whether a file was written (false if the user closed the dialog).
#[tauri::command]
async fn export(app: AppHandle, format: String) -> Result<bool, String> {
    let (name, text) = match format.as_str() {
        "csv" => ("CSV", core(&app).db.export_csv()),
        "json" => ("JSON", core(&app).db.export_json()),
        _ => return Err("Unknown export format.".into()),
    };
    let text = text.map_err(|e| e.to_string())?;
    #[allow(unused_mut)]
    let mut dialog = app.dialog().file().add_filter(name, &[&format]).set_file_name(format!("focus-history.{format}"));
    #[cfg(desktop)]
    if let Some(w) = app.get_webview_window("dashboard") {
        dialog = dialog.set_parent(&w);
    }
    let Some(path) = dialog.blocking_save_file() else { return Ok(false) };
    // Through the plugin because Android answers with a content:// address, not a path.
    let options = OpenOptions::new().write(true).create(true).truncate(true).clone();
    let mut file = app.fs().open(path, options).map_err(|e| e.to_string())?;
    file.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = platform::plugins(builder);
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_notification::init());
    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&config_dir)?;
            std::fs::create_dir_all(&data_dir)?;
            let settings_path = config_dir.join("settings.json");
            let settings = Settings::load(&settings_path);
            let db = Db::open(&data_dir.join("focus.db"))?;
            let app = app.handle();
            app.manage(Mutex::new(Core {
                timer: Timer::new(),
                completed_today: db.completed_today()?,
                db,
                settings,
                settings_path,
                hotkeys: Hotkeys::default(),
                hotkeys_paused: false,
                error: None,
                sent: None,
            }));
            platform::init(app)?;

            let app = app.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(100));
                if core(&app).timer.is_running() {
                    let app2 = app.clone();
                    let _ = app.run_on_main_thread(move || transition(&app2, |t, _, now| t.tick(now)));
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            view,
            act,
            dismiss,
            set_target,
            save_settings,
            reset_keys,
            pause_hotkeys,
            stats,
            export,
            #[cfg(mobile)]
            platform::set_hidden
        ])
        .build(tauri::generate_context!())
        .expect("failed to start Focus Interval Trainer");

    // On a phone the system ends the process at will, so there the block is restored instead.
    #[cfg(mobile)]
    app.run(|_, _| {});
    #[cfg(desktop)]
    app.run(|app, event| match event {
        // Quitting mid-block is abandoning it.
        tauri::RunEvent::Exit if core(app).timer.is_running() => run_action(app, Action::Start),
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Reopen { .. } => platform::show_main(app),
        _ => {}
    });
}
