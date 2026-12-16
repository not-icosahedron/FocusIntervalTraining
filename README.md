# Focus Interval Trainer

A small always-on-top timer for rebuilding concentration, based on Cal Newport's
focus interval training. Pick a length, work on one thing, and if you drift off,
press the restart hotkey: the block starts again from zero. There is no pause.
When a length feels comfortable, add five minutes, up to 90.

Built with Tauri v2, React and SQLite. It makes no network requests.

## Use

| Action | Default (`Cmd` on macOS) | Works while another app has focus |
| --- | --- | --- |
| Distraction restart | `Ctrl+Shift+R` | always |
| Start / abandon | `Ctrl+Shift+S` | yes, can be turned off |
| Always on top | `Ctrl+Shift+P` | off, can be turned on |
| Timer / dashboard | `Ctrl+Shift+D` | off, can be turned on |
| Cancel safeguard | `Esc`, or press restart again | during the countdown only |

A system-wide hotkey is taken away from every other app: with the defaults, browsers
lose `Ctrl+Shift+R` (hard reload) and many apps lose `Ctrl+Shift+S` (Save As)
while this is running. Change them in Settings if that bothers you.

Closing the timer hides it. Show it again, or quit, from the tray icon. Quitting
during a block counts as abandoning it.

## Develop

Needs Node 20.19 or later, Rust, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```
npm install
npm run tauri dev      # run
npm test               # Rust tests (run `npm run build` once first)
npm run tauri build    # installers, in src-tauri/target/release/bundle
```

Installers can only be built on their own system, so `.github/workflows/build.yml`
builds all three. They are not code-signed: Windows and macOS will warn on first launch.

| File | What it does |
| --- | --- |
| `src-tauri/src/timer.rs` | The state machine. Pure, takes the time as an argument |
| `src-tauri/src/db.rs` | History, statistics, streaks, badges, export |
| `src-tauri/src/settings.rs` | Preferences and hotkey validation |
| `src-tauri/src/lib.rs` | Hotkeys, tray, windows, commands |
| `src/` | The two windows (`Compact.tsx`, `Dashboard.tsx`) and the synthesized sounds |

History (`focus.db`) and preferences (`settings.json`) are in the app data folder:
`%APPDATA%`, `~/Library/Application Support`, or `~/.local/share` and `~/.config`,
under `io.github.not-icosahedron.focus-interval-trainer`.

## Platform notes

- **macOS:** the hotkeys use an API that needs no Accessibility or Input Monitoring permission.
- **Linux, X11:** hotkeys work directly.
- **Linux, Wayland:** apps can't register system-wide hotkeys. In your desktop's keyboard
  settings, bind keys to `focus-interval-trainer --restart`, `--start`, `--cancel`, `--pin`
  or `--dashboard`, which control the running app. Always on top is also up to the compositor.
- **Sleep:** if the computer sleeps during a block, the countdown keeps going on Windows and
  stops on macOS and Linux.
