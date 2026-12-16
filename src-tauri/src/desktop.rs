//! Everything only a computer has: windows, system-wide hotkeys, the tray.
use crate::settings::{Action, Settings};
use crate::{core, publish, Hotkeys};
use std::collections::{BTreeMap, BTreeSet};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_window_state::StateFlags;

pub fn plugins(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder
        .plugin(tauri_plugin_single_instance::init(|app, args, _| second_launch(app, &args)))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION)
                .with_denylist(&["focus"])
                .build(),
        )
        .on_window_event(window_event)
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    pin(app, core(app).settings.always_on_top);
    init_hotkeys(app);
    build_tray(app)
}

fn window_event(window: &Window, event: &WindowEvent) {
    match event {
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
    }
}

/// The actions that are about windows rather than the timer.
pub fn run_action(app: &AppHandle, action: Action) {
    match action {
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
        _ => {}
    }
}

pub fn after_transition(app: &AppHandle) {
    sync_cancel_hotkey(app);
}

pub fn settings_changed(app: &AppHandle) {
    let on = core(app).settings.always_on_top;
    pin(app, on);
    sync_hotkeys(app);
}

fn pin(app: &AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(on);
    }
}

/// Deep focus stands in for the small timer while it is open.
pub fn show_main(app: &AppHandle) {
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
        c.hotkeys = Hotkeys { active, failed, unavailable: None };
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
        let _ = app.run_on_main_thread(move || crate::run_action(&app2, action));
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
            crate::run_action(&app2, action);
        }
    });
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
