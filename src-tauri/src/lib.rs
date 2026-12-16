//! Wires the pure timer to the desktop: hotkeys, tray, windows, storage.
//!
//! Everything that touches `Core` and the hotkey registry runs on the main
//! thread. The mutex is never held across a Tauri call that may need that thread.
mod db;
mod settings;
mod timer;

use db::{Db, Stats};
use serde::Serialize;
use settings::{Action, Settings};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_window_state::StateFlags;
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
    clock: Instant,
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

impl Core {
    fn view(&self) -> View {
        View {
            timer: self.timer.snapshot(self.clock.elapsed(), self.settings.target_minutes),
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
        let event = f(&mut c.timer, &c.settings, c.clock.elapsed());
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
    sync_cancel_hotkey(app);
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
        Action::Pin => {
            let on = {
                let mut c = core(app);
                let new = Settings { always_on_top: !c.settings.always_on_top, ..c.settings.clone() };
                c.error = c.apply_settings(new).err();
                c.settings.always_on_top
            };
            pin(app, on);
            publish(app);
        }
        Action::Dashboard => toggle_window(app, "dashboard"),
        Action::DeepFocus => toggle_window(app, "focus"),
    }
}

fn pin(app: &AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(on);
    }
}

/// Deep focus stands in for the small timer while it is open.
fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("focus").or_else(|| app.get_webview_window("main")) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Opens the window if it is closed. Otherwise deep focus closes, and the dashboard
/// closes if it has focus or comes forward if not.
fn toggle_window(app: &AppHandle, label: &'static str) {
    if let Some(w) = app.get_webview_window(label) {
        // The dashboard decides for itself: is_focused() is false here while the page has the keyboard.
        let _ = if label == "focus" { w.close() } else { w.emit("toggle-dashboard", ()) };
        return;
    }
    // Building a window from an event handler deadlocks on Windows.
    let app = app.clone();
    std::thread::spawn(move || {
        let mut window = WebviewWindowBuilder::new(&app, label, WebviewUrl::default()).title("Focus Interval Trainer");
        let main = app.get_webview_window("main");
        if label == "dashboard" {
            window = window.inner_size(820.0, 720.0).min_inner_size(520.0, 420.0);
        } else {
            // Full screen on the monitor the timer is on, and dark from the first frame.
            let at = main.as_ref().and_then(|w| Some(w.outer_position().ok()?.to_logical::<f64>(w.scale_factor().ok()?)));
            if let Some(at) = at {
                window = window.position(at.x, at.y);
            }
            window = window.decorations(false).fullscreen(true).background_color(Color(27, 34, 41, 255));
        }
        let Ok(window) = window.build() else { return };
        if let (Some(main), "focus") = (main, label) {
            let _ = main.hide();
        }
        // A new window's page has no keyboard focus on Windows, so Esc and the hotkeys would miss it.
        let _ = window.as_ref().set_focus();
    });
}

/// Re-registers every system-wide binding except Cancel. Main thread only.
fn sync_hotkeys(app: &AppHandle) {
    let (settings, paused) = {
        let c = core(app);
        if c.hotkeys.unavailable.is_some() {
            return;
        }
        (c.settings.clone(), c.hotkeys_paused)
    };
    let registry = app.global_shortcut();
    let _ = registry.unregister_all();
    let mut active = BTreeSet::new();
    let mut failed = BTreeMap::new();
    if !paused {
        for (action, key) in settings.shortcuts().unwrap_or_default() {
            if action != Action::Restart && !settings.global.contains(&action) {
                continue;
            }
            match registry.register(key) {
                Ok(()) => {
                    active.insert(action);
                }
                Err(e) => {
                    failed.insert(action, e.to_string());
                }
            }
        }
        let mut c = core(app);
        c.hotkeys.active = active;
        c.hotkeys.failed = failed;
    }
    sync_cancel_hotkey(app);
    publish(app);
}

/// Holds the Cancel key (Escape by default) only while a safeguard window is
/// open, so other apps keep it the rest of the time. Main thread only.
fn sync_cancel_hotkey(app: &AppHandle) {
    let (key, wanted) = {
        let c = core(app);
        if c.hotkeys.unavailable.is_some() {
            return;
        }
        let key = c.settings.shortcuts().ok().and_then(|k| k.get(&Action::Cancel).copied());
        (key, c.timer.in_safeguard() && !c.hotkeys_paused)
    };
    let Some(key) = key else { return };
    let registry = app.global_shortcut();
    if wanted != registry.is_registered(key) {
        // If another app owns the key, pressing Restart again still cancels.
        let _ = if wanted { registry.register(key) } else { registry.unregister(key) };
    }
}

fn hotkey_pressed(app: &AppHandle, key: &tauri_plugin_global_shortcut::Shortcut) {
    let bindings = core(app).settings.shortcuts().unwrap_or_default();
    if let Some((&action, _)) = bindings.iter().find(|(_, k)| *k == key) {
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || run_action(&app2, action));
    }
}

fn init_hotkeys(app: &AppHandle) {
    let wayland = cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some();
    let unavailable = if wayland {
        Some("Wayland doesn't let apps register system-wide hotkeys. In your desktop's keyboard settings, bind a key to: focus-interval-trainer --restart".to_string())
    } else {
        let plugin = tauri_plugin_global_shortcut::Builder::new()
            .with_handler(|app, key, event| {
                if event.state == ShortcutState::Pressed {
                    hotkey_pressed(app, key);
                }
            })
            .build();
        // Registered here, not on the builder, so a failure leaves a usable app.
        app.plugin(plugin).err().map(|e| format!("System-wide hotkeys are unavailable: {e}"))
    };
    core(app).hotkeys.unavailable = unavailable;
    sync_hotkeys(app);
}

/// A second launch lands here: `--restart` and friends drive the running app
/// (for compositor key bindings), anything else brings it to the front.
fn second_launch(app: &AppHandle, args: &[String]) {
    let actions: Vec<Action> =
        args.iter().filter_map(|a| serde_json::from_value(a.strip_prefix("--")?.replace('-', "_").into()).ok()).collect();
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if actions.is_empty() {
            show_main(&app2);
        }
        for action in actions {
            run_action(&app2, action);
        }
    });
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
    pin(app, core(app).settings.always_on_top);
    sync_hotkeys(app);
}

/// Lets the settings page record a combination that is currently a live hotkey.
#[tauri::command]
fn pause_hotkeys(app: AppHandle, paused: bool) {
    core(&app).hotkeys_paused = paused;
    sync_hotkeys(&app);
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
    let mut dialog = app.dialog().file().add_filter(name, &[&format]).set_file_name(format!("focus-history.{format}"));
    if let Some(w) = app.get_webview_window("dashboard") {
        dialog = dialog.set_parent(&w);
    }
    let Some(path) = dialog.blocking_save_file() else { return Ok(false) };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(true)
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[&item("show", "Show / Hide Timer")?, &item("pin", "Toggle Always on Top")?, &item("quit", "Quit")?],
    )?;
    let mut tray = TrayIconBuilder::new().tooltip("Focus Interval Trainer").menu(&menu).on_menu_event(|app, event| {
        match event.id().as_ref() {
            "show" => match app.get_webview_window("main") {
                Some(w) if w.is_visible().unwrap_or(false) => {
                    let _ = w.hide();
                }
                _ => show_main(app),
            },
            "pin" => run_action(app, Action::Pin),
            "quit" => app.exit(0),
            _ => {}
        }
    });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| second_launch(app, &args)))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION)
                .with_denylist(&["focus"])
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&config_dir)?;
            std::fs::create_dir_all(&data_dir)?;
            let settings_path = config_dir.join("settings.json");
            let settings = Settings::load(&settings_path);
            let db = Db::open(&data_dir.join("focus.db"))?;
            let app = app.handle();
            pin(app, settings.always_on_top);
            app.manage(Mutex::new(Core {
                // shortcut: on macOS and Linux this clock stops while the computer sleeps (on Windows it
                // keeps running), use a boot-time clock if sleep should count the same everywhere
                clock: Instant::now(),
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
            init_hotkeys(app);
            build_tray(app)?;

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
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { .. } if window.label() == "main" => window.app_handle().exit(0),
            WindowEvent::CloseRequested { .. } if window.label() == "focus" => {
                if let Some(main) = window.app_handle().get_webview_window("main") {
                    let _ = main.show();
                }
            }
            // Closed in the middle of recording a key binding.
            WindowEvent::Destroyed if window.label() == "dashboard" => {
                let app = window.app_handle();
                if std::mem::take(&mut core(app).hotkeys_paused) {
                    sync_hotkeys(app);
                }
            }
            _ => {}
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
            export
        ])
        .build(tauri::generate_context!())
        .expect("failed to start Focus Interval Trainer");

    app.run(|app, event| match event {
        // Quitting mid-block is abandoning it.
        RunEvent::Exit if core(app).timer.is_running() => run_action(app, Action::Start),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main(app),
        _ => {}
    });
}
