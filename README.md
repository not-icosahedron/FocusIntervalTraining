<div align="center">

# Focus Interval Trainer

**A small, strict timer for rebuilding your concentration.**

[![build](https://github.com/not-icosahedron/FocusIntervalTraining/actions/workflows/build.yml/badge.svg)](https://github.com/not-icosahedron/FocusIntervalTraining/actions/workflows/build.yml)

<img src="docs/theme-deep-slate.png" width="390" alt="The compact timer counting down a 25-minute block, with four dots for the blocks completed today">

</div>

Based on Cal Newport's focus interval training. Pick a length and work on one thing.
If you drift off, press the restart hotkey and the block starts again from zero.
**There is no pause.** When a length feels comfortable, add five minutes, up to 90.

For Windows, macOS, Linux and Android. It works offline, makes no network requests and keeps
your history on your device.

[Download](#download) · [Features](#features) · [Hotkeys](#hotkeys) · [Platform notes](#platform-notes) · [Develop](#develop)

## Download

| System | Download | Size |
| --- | --- | --- |
| **Windows** 10 and 11 (x64) | **[Installer](https://github.com/not-icosahedron/FocusIntervalTraining/releases/latest/download/Focus-Interval-Trainer-Windows-Setup.exe)** | 2.6 MB |
| | [Portable, no installation](https://github.com/not-icosahedron/FocusIntervalTraining/releases/latest/download/Focus-Interval-Trainer-Windows-Portable.exe) | 9.7 MB |
| | [MSI package](https://github.com/not-icosahedron/FocusIntervalTraining/releases/latest/download/Focus-Interval-Trainer-Windows.msi) | 3.6 MB |
| **macOS** (Apple Silicon) | **[Disk image](https://github.com/not-icosahedron/FocusIntervalTraining/releases/latest/download/Focus-Interval-Trainer-macOS.dmg)** | 3.1 MB |
| **Linux** (x64) | **[AppImage, no installation](https://github.com/not-icosahedron/FocusIntervalTraining/releases/latest/download/Focus-Interval-Trainer-Linux.AppImage)** | 82 MB |
| | [Debian and Ubuntu package](https://github.com/not-icosahedron/FocusIntervalTraining/releases/latest/download/Focus-Interval-Trainer-Linux.deb) | 3.7 MB |
| **Android** 8 or later | **[APK](https://github.com/not-icosahedron/FocusIntervalTraining/releases/latest/download/Focus-Interval-Trainer-Android.apk)** | 14.8 MB |

These always point to the newest version. Older ones are on the
[releases page](https://github.com/not-icosahedron/FocusIntervalTraining/releases).

- **First launch:** the files are not signed with a paid certificate, so Windows and macOS
  warn you, and Android asks you to allow installing from your browser or file manager.
- **Tested so far:** used by hand on Windows only. The other versions build and pass the
  automated tests, but have not been tried on a real device yet.
- **Updating:** quit the running app before opening a newer version. Only one copy runs at a
  time, so otherwise the old one comes to the front.
- **Portable versions** are one file you can run from anywhere, but history and settings stay
  in your user folder on each computer, shared with the installed version. The Windows one
  needs the WebView2 runtime, which Windows 11 includes.

## Features

Screenshots show sample data.

### A timer that stays out of the way

<img src="docs/controls.png" width="390" align="right" alt="The timer before a block, with the length picker and its controls showing: start, restart, dashboard, deep focus, pin and close">

- Choose the length before each block: − and + move it by 5 minutes, or pick any from 5 to 90.
- Frameless, 260 × 150 and resizable, on top of your other windows unless you unpin it.
- Controls appear only when you point at it. Drag it from anywhere.
- One dot for each block completed today.
- Remembers its size and position. Hide it from the tray, or quit with the cross.
- Measures time from a monotonic clock, so a busy computer can't make it drift.

<br clear="both">

### Deep focus

<img src="docs/deep-focus.png" width="640" alt="Deep focus: the countdown alone, filling the whole screen">

- `F11` or the corners button fills the screen with nothing but the timer. `Esc` takes you back.
- The controls and the mouse pointer disappear until you move the mouse.
- The display stays on while a block is running.

### Slips have a consequence

| 1. You press restart | 2. The block starts over |
| --- | --- |
| <img src="docs/safeguard.png" width="390" alt="Safeguard countdown reading: Resetting in 4s. Press again to cancel"> | <img src="docs/reset.png" width="390" alt="The timer back at 25:00 with a terracotta ripple around the edge"> |
| A 5-second safeguard runs while the timer keeps counting. Press again, or `Esc`, if it was a misclick: no time is lost and nothing is logged. | Otherwise the slip is logged, you hear a low double tap, and a fresh block begins with a chime. |

The hotkey works while any other app has focus, and no popup asks you why. The safeguard
can last 1 to 15 seconds, or be turned off so that resets are instant.

### A calm finish

<img src="docs/completed.png" width="390" align="right" alt="A completed block at 00:00 with a gold glow and the buttons Next block and Done">

- A singing bowl, a gold glow, and a suggestion to rest before the next block.
- Four sounds in all: start, consequence, restart and goal. Each can be previewed and
  muted, with one master volume.
- Complete silence while the countdown runs.

<br clear="both">

### Tracking

<img src="docs/tracking.png" width="640" alt="Tracking page: today's focus time against the 4-hour limit, a 14-day bar chart, a 30-day heatmap and the session log">

- Today's focus time against a 4-hour limit. It warns you gently and never locks you out.
- Completed blocks, resets, and the clean completion rate: `completed / (completed + resets)`.
- A 14-day chart, a 30-day heatmap, a session log and a day-by-day table.
- Export to CSV or JSON.

### Progression at your own pace

<img src="docs/progression.png" width="640" alt="Progression page: current interval with level controls, the 5 to 90 minute ladder, streaks and milestones">

- A ladder from 5 to 90 minutes in 5-minute steps. Only you decide when to move.
- A quiet nudge after 14 active days or 14 clean blocks at one length.
- Streaks for days in a row and for blocks with no resets.
- Six milestones, from *First Unbroken Block* to *90-Minute Summit*.

### On your phone

| Choose | Focus | Slip |
| --- | --- | --- |
| <img src="docs/phone-idle.png" width="250" alt="Android app before a block, with the length picker and a Start button"> | <img src="docs/phone-focus.png" width="250" alt="A running block with a large button: I got distracted"> | <img src="docs/phone-safeguard.png" width="250" alt="The safeguard countdown with a button to keep going"> |

- Phones have no global hotkeys, so restarting is one large button.
- Lock the phone or switch apps and the block keeps counting. A notification tells you when it ends.
- Same rules, tracking, progression, sounds and themes. History is separate from your computer's.

### Themes and settings

| Deep Slate | Forest Mist | Twilight Ink |
| --- | --- | --- |
| <img src="docs/theme-deep-slate.png" alt="Deep Slate theme"> | <img src="docs/theme-forest-mist.png" alt="Forest Mist theme"> | <img src="docs/theme-twilight-ink.png" alt="Twilight Ink theme"> |
| **Warm Sand** | **Paper Light** | |
| <img src="docs/theme-warm-sand.png" alt="Warm Sand theme"> | <img src="docs/theme-paper-light.png" alt="Paper Light theme"> | Backgrounds drift slowly, or stay still if you prefer. |

<details>
<summary>See the settings page</summary>

<img src="docs/settings.png" width="640" alt="Settings page: safeguard, hotkeys, sound and appearance">

</details>

## Hotkeys

All of them can be changed in Settings, which refuses duplicates and can restore the defaults.

| Action | Default (`Cmd` on macOS) | Works while another app has focus |
| --- | --- | --- |
| Distraction restart | `Ctrl+Shift+R` | always |
| Start / abandon | `Ctrl+Shift+S` | yes, can be turned off |
| Always on top | `Ctrl+Shift+P` | off, can be turned on |
| Timer / dashboard | `Ctrl+Shift+D` | off, can be turned on |
| Deep focus, full screen | `F11` | off, can be turned on |
| Cancel safeguard | `Esc`, or press restart again | during the countdown only |

A system-wide hotkey is taken away from every other app: with the defaults, browsers
lose `Ctrl+Shift+R` (hard reload) and many apps lose `Ctrl+Shift+S` (Save As)
while this is running.

Closing the timer quits the app, and quitting during a block counts as abandoning it.
To keep it running out of sight, use *Show / Hide Timer* in the tray menu.

## Platform notes

- **macOS:** the hotkeys use an API that needs no Accessibility or Input Monitoring permission.
- **Linux, X11:** hotkeys work directly.
- **Linux, Wayland:** apps can't register system-wide hotkeys. In your desktop's keyboard
  settings, bind keys to `focus-interval-trainer --restart`, `--start`, `--cancel`, `--pin`,
  `--dashboard` or `--deep-focus`, which control the running app. Always on top is also up to the compositor.
- **Android:** allow notifications when asked, or the end of a block passes silently while the
  app is in the background. Restarting the phone ends the block. The APK is signed with a
  temporary key, so a newer one may ask you to uninstall first, which deletes your history:
  export it before.
- **Sleep:** if the computer sleeps during a block, the countdown keeps going on Windows and
  stops on macOS and Linux.

## Develop

Built with Tauri v2 (Rust), React, TypeScript, Tailwind CSS and SQLite.

Needs Node 20.19 or later, Rust, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```
npm install
npm run tauri dev      # run
npm test               # Rust tests (run `npm run build` once first)
npm run tauri build    # installers, in src-tauri/target/release/bundle
npm run tauri android build -- --apk --target aarch64   # needs the Android SDK and NDK
```

Installers can only be built on their own system, so `.github/workflows/build.yml`
builds all three.

| File | What it does |
| --- | --- |
| `src-tauri/src/timer.rs` | The state machine. Pure, takes the time as an argument |
| `src-tauri/src/db.rs` | History, statistics, streaks, badges, export |
| `src-tauri/src/settings.rs` | Preferences and hotkey validation |
| `src-tauri/src/lib.rs` | What all platforms share: transitions, commands, startup |
| `src-tauri/src/desktop.rs` | Hotkeys, tray, windows |
| `src-tauri/src/mobile.rs` | Surviving in the background, the end-of-block alarm |
| `src-tauri/gen/android/` | The Android Studio project |
| `src/` | The pages (`Timer.tsx`, also used for deep focus, `Dashboard.tsx`, and `Phone.tsx` around both) and the synthesized sounds |

History (`focus.db`) and preferences (`settings.json`) are in the app data folder:
`%APPDATA%`, `~/Library/Application Support`, or `~/.local/share` and `~/.config`,
under `io.github.not-icosahedron.focus-interval-trainer`.

## License

[MIT](LICENSE)
