import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { comboOf, isPhone, keyLabel, type Action, type CueName, type Settings, type View } from "./api";
import { play } from "./audio";

const themes = [
  ["deep-slate", "Deep Slate"],
  ["forest-mist", "Forest Mist"],
  ["warm-sand", "Warm Sand"],
  ["twilight-ink", "Twilight Ink"],
  ["paper-light", "Paper Light"],
];
const cues: [CueName, string][] = [
  ["start", "Start chime"],
  ["consequence", "Consequence (reset)"],
  ["restart", "Restart chime"],
  ["goal", "Goal reached"],
];
const actions: [Action, string][] = [
  ["restart", "Distraction restart"],
  ["start", "Start / abandon"],
  ["pin", "Always on top"],
  ["dashboard", "Timer / dashboard"],
  ["deep_focus", "Deep focus"],
  ["cancel", "Cancel safeguard"],
];

const without = <T,>(list: T[], item: T) => list.filter((x) => x !== item);

export function SettingsPage({ view }: { view: View }) {
  const { settings, hotkeys } = view;
  const [error, setError] = useState("");
  const [volume, setVolume] = useState(settings.volume);
  const [recording, setRecording] = useState<Action | null>(null);

  const run = (command: string, args?: Record<string, unknown>) =>
    invoke(command, args).then(() => setError(""), (e) => setError(String(e)));
  const save = (patch: Partial<Settings>) => run("save_settings", { settings: { ...settings, ...patch } });

  useEffect(() => {
    if (!recording) return;
    // Paused so that a combination in use reaches this window to be recorded.
    void invoke("pause_hotkeys", { paused: true });
    const stop = () => setRecording(null);
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopImmediatePropagation();
      const combo = comboOf(e);
      if (!combo) return;
      stop();
      if (combo === "Escape" && recording !== "cancel") return;
      void save({ keys: { ...settings.keys, [recording]: combo } });
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("blur", stop);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("blur", stop);
      void invoke("pause_hotkeys", { paused: false });
    };
    // Only `recording` matters: re-running on each view update would drop the pause.
  }, [recording]);

  return (
    <>
      {error && <p role="alert" className="text-danger">{error}</p>}

      <section className="card">
        <h2>Safeguard</h2>
        <label className="row">
          Wait before resetting, so a misclick can be cancelled
          <input type="checkbox" className="size-4" checked={settings.safeguard_enabled} onChange={(e) => save({ safeguard_enabled: e.target.checked })} />
        </label>
        <label className="row">
          Seconds to cancel
          <select className="btn bg-card" disabled={!settings.safeguard_enabled} value={settings.safeguard_seconds} onChange={(e) => save({ safeguard_seconds: Number(e.target.value) })}>
            {Array.from({ length: 15 }, (_, i) => <option key={i}>{i + 1}</option>)}
          </select>
        </label>
      </section>

      {!isPhone && <section className="card">
        <h2>Hotkeys</h2>
        {hotkeys.unavailable && <p className="mb-2 text-gold">{hotkeys.unavailable}</p>}
        {actions.map(([action, label]) => (
          <div key={action} className="row">
            <div className="flex-1">
              {label}
              {hotkeys.failed[action] && (
                <div className="text-[13px] text-danger">Another app may be using this, so it only works while this app has focus.</div>
              )}
            </div>
            {action === "restart" ? (
              <span className="text-dim">Works everywhere</span>
            ) : action === "cancel" ? (
              <span className="text-dim">Only during the countdown</span>
            ) : (
              <label className="flex items-center gap-2 text-dim">
                Works everywhere
                <input
                  type="checkbox"
                  className="size-4"
                  checked={settings.global.includes(action)}
                  onChange={(e) => save({ global: e.target.checked ? [...settings.global, action] : without(settings.global, action) })}
                />
              </label>
            )}
            <button className="btn w-40" aria-label={`Change the ${label} hotkey`} onClick={() => setRecording(action)}>
              {recording === action ? "Press keys…" : keyLabel(settings.keys[action])}
            </button>
          </div>
        ))}
        <button className="btn mt-3" onClick={() => run("reset_keys")}>Reset to defaults</button>
      </section>}

      <section className="card">
        <h2>Sound</h2>
        <label className="row">
          Master volume
          <input
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={volume}
            onChange={(e) => setVolume(Number(e.target.value))}
            onPointerUp={() => save({ volume })}
            onTouchEnd={() => save({ volume })}
            onKeyUp={() => save({ volume })}
          />
        </label>
        {cues.map(([cue, label]) => (
          <div key={cue} className="row">
            <span className="flex-1">{label}</span>
            <label className="flex items-center gap-2 text-dim">
              Mute
              <input
                type="checkbox"
                className="size-4"
                checked={settings.muted.includes(cue)}
                onChange={(e) => save({ muted: e.target.checked ? [...settings.muted, cue] : without(settings.muted, cue) })}
              />
            </label>
            <button className="btn" aria-label={`Preview ${label}`} onClick={() => play({ ...settings, volume, muted: [] }, [cue, 0])}>Preview</button>
          </div>
        ))}
      </section>

      <section className="card">
        <h2>Appearance</h2>
        <label className="row">
          Theme
          <select className="btn bg-card" value={settings.theme} onChange={(e) => save({ theme: e.target.value })}>
            {themes.map(([id, name]) => <option key={id} value={id}>{name}</option>)}
          </select>
        </label>
        <label className="row">
          Still background
          <input type="checkbox" className="size-4" checked={settings.low_motion} onChange={(e) => save({ low_motion: e.target.checked })} />
        </label>
        {!isPhone && <label className="row">
          Keep the timer on top of other windows
          <input type="checkbox" className="size-4" checked={settings.always_on_top} onChange={(e) => save({ always_on_top: e.target.checked })} />
        </label>}
      </section>
    </>
  );
}
