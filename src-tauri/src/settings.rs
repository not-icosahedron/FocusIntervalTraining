use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::{fs, io};
#[cfg(desktop)]
use tauri_plugin_global_shortcut::{Code, Shortcut};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Restart,
    Start,
    Pin,
    Dashboard,
    DeepFocus,
    Cancel,
}

#[cfg(desktop)]
impl Action {
    pub const ALL: [Action; 6] =
        [Action::Restart, Action::Start, Action::Pin, Action::Dashboard, Action::DeepFocus, Action::Cancel];

    fn label(self) -> &'static str {
        match self {
            Action::Restart => "Distraction restart",
            Action::Start => "Start / abandon",
            Action::Pin => "Always on top",
            Action::Dashboard => "Timer / dashboard",
            Action::DeepFocus => "Deep focus",
            Action::Cancel => "Cancel safeguard",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cue {
    Start,
    Consequence,
    Restart,
    Goal,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    DeepSlate,
    ForestMist,
    WarmSand,
    TwilightInk,
    PaperLight,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub target_minutes: u32,
    pub safeguard_enabled: bool,
    pub safeguard_seconds: u32,
    pub theme: Theme,
    pub low_motion: bool,
    pub volume: f32,
    pub muted: BTreeSet<Cue>,
    pub always_on_top: bool,
    /// Modifiers in the order Ctrl, Alt, Shift, Super, then a
    /// `KeyboardEvent.code`. The frontend compares these strings directly.
    pub keys: BTreeMap<Action, String>,
    /// Actions besides Restart that also work while another app has focus.
    pub global: BTreeSet<Action>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            target_minutes: 20,
            safeguard_enabled: true,
            safeguard_seconds: 5,
            theme: Theme::DeepSlate,
            low_motion: false,
            volume: 0.6,
            muted: BTreeSet::new(),
            always_on_top: true,
            keys: default_keys(),
            global: default_global(),
        }
    }
}

pub fn default_keys() -> BTreeMap<Action, String> {
    let mods = if cfg!(target_os = "macos") { "Shift+Super" } else { "Ctrl+Shift" };
    BTreeMap::from([
        (Action::Restart, format!("{mods}+KeyR")),
        (Action::Start, format!("{mods}+KeyS")),
        (Action::Pin, format!("{mods}+KeyP")),
        (Action::Dashboard, format!("{mods}+KeyD")),
        (Action::DeepFocus, "F11".into()),
        (Action::Cancel, "Escape".into()),
    ])
}

pub fn default_global() -> BTreeSet<Action> {
    BTreeSet::from([Action::Start])
}

pub fn valid_target(minutes: u32) -> bool {
    (5..=90).contains(&minutes) && minutes % 5 == 0
}

impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        if !valid_target(self.target_minutes) {
            return Err("Interval must be 5 to 90 minutes in steps of 5.".into());
        }
        if !(1..=15).contains(&self.safeguard_seconds) {
            return Err("Safeguard must be 1 to 15 seconds.".into());
        }
        if !(0.0..=1.0).contains(&self.volume) {
            return Err("Volume must be between 0 and 1.".into());
        }
        #[cfg(desktop)]
        self.shortcuts()?;
        Ok(())
    }

    #[cfg(desktop)]
    /// Every binding, parsed. Fails on a missing, unusable or duplicate one.
    pub fn shortcuts(&self) -> Result<BTreeMap<Action, Shortcut>, String> {
        let mut out: BTreeMap<Action, Shortcut> = BTreeMap::new();
        for action in Action::ALL {
            let text = self.keys.get(&action).ok_or_else(|| format!("No key set for {}.", action.label()))?;
            let key: Shortcut = text.parse().map_err(|_| format!("{text} can't be used as a shortcut."))?;
            // A bare letter as a system-wide hotkey would swallow normal typing.
            if action != Action::Cancel && key.mods.is_empty() && !is_function_key(key.key) {
                return Err("Add a modifier such as Ctrl, Alt or Shift to that key.".into());
            }
            if let Some((other, _)) = out.iter().find(|(_, k)| **k == key) {
                return Err(format!("That shortcut is already used for {}.", other.label()));
            }
            out.insert(action, key);
        }
        Ok(out)
    }

    /// A missing file gives defaults. An unreadable one is kept as `.bad` so the
    /// next save does not silently destroy the user's bindings.
    pub fn load(path: &Path) -> Settings {
        let Ok(text) = fs::read_to_string(path) else {
            return Settings::default();
        };
        let parsed = serde_json::from_str::<Settings>(&text);
        #[cfg(desktop)]
        let parsed = parsed.map(|mut s| {
            // Files from before deep focus existed have no key for it.
            if !s.keys.contains_key(&Action::DeepFocus) {
                s.keys.insert(Action::DeepFocus, "F11".into());
                if s.shortcuts().is_err() {
                    s.keys.insert(Action::DeepFocus, "Ctrl+Alt+Shift+F11".into());
                }
            }
            s
        });
        match parsed {
            Ok(s) if s.validate().is_ok() => s,
            _ => {
                let _ = fs::rename(path, path.with_extension("json.bad"));
                Settings::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        fs::rename(tmp, path)
    }
}

#[cfg(desktop)]
fn is_function_key(code: Code) -> bool {
    code.to_string().strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_survive_a_round_trip() {
        let dir = std::env::temp_dir().join(format!("fit-settings-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());

        let s = Settings { target_minutes: 45, ..Settings::default() };
        s.validate().unwrap();
        s.save(&path).unwrap();
        s.save(&path).unwrap(); // replaces an existing file
        assert_eq!(Settings::load(&path), s);

        // A file from an older version keeps its bindings, even one on the new default.
        let mut old = s.clone();
        old.keys.insert(Action::Pin, "F11".into());
        old.keys.remove(&Action::DeepFocus);
        old.save(&path).unwrap();
        let loaded = Settings::load(&path);
        assert_eq!((loaded.target_minutes, loaded.keys[&Action::Pin].as_str()), (45, "F11"));
        assert_eq!(loaded.keys[&Action::DeepFocus], "Ctrl+Alt+Shift+F11");

        fs::write(&path, "{ nope").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert!(dir.join("settings.json.bad").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_bad_values_and_key_conflicts() {
        let with_start_key = |key: &str| {
            let mut s = Settings::default();
            s.keys.insert(Action::Start, key.into());
            s.validate()
        };
        assert!(Settings { target_minutes: 22, ..Default::default() }.validate().is_err());
        assert!(Settings { target_minutes: 95, ..Default::default() }.validate().is_err());
        assert!(Settings { safeguard_seconds: 0, ..Default::default() }.validate().is_err());
        assert!(Settings { volume: f32::NAN, ..Default::default() }.validate().is_err());
        assert!(with_start_key(&default_keys()[&Action::Restart]).is_err());
        assert!(with_start_key("KeyS").is_err());
        assert!(with_start_key("Ctrl+Nonsense").is_err());
        assert!(with_start_key("F9").is_ok());
        assert!(with_start_key("Ctrl+Alt+Digit1").is_ok());
    }
}
