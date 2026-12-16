import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useRef, useState } from "react";
import { act, clock, keyLabel, LENGTHS, setTarget, useTauriEvent, type TimerCue, type View } from "./api";
import { play } from "./audio";
import { Icon } from "./icons";

/** The small floating timer, or with `deep`, the same timer filling the screen. */
export function Timer({ view, deep }: { view: View; deep: boolean }) {
  const { timer, settings, completed_today } = view;
  const { phase } = timer;
  const running = phase === "focusing" || phase === "safeguard";
  // The key restarts the CSS animation when two resets come close together.
  const [ripple, setRipple] = useState(0);

  const current = useRef(settings);
  useEffect(() => void (current.current = settings), [settings]);
  useTauriEvent<TimerCue>(
    "cue",
    useCallback((cue) => {
      if (cue === "reset") setRipple((n) => n + 1);
      if (deep) return; // The small timer's window is still there, hidden, and plays the sounds.
      const s = current.current;
      if (cue === "started") void play(s, ["start", 0]);
      if (cue === "completed") void play(s, ["goal", 0]);
      // 0.5 s matches RESTART_DELAY in timer.rs.
      if (cue === "reset") void play(s, ["consequence", 0], ["restart", 0.5]);
    }, [deep]),
  );
  const awake = useDeepFocus(deep, phase, running);

  return (
    <main
      className="compact"
      data-phase={phase}
      data-deep={deep || undefined}
      data-awake={awake || undefined}
      onMouseDown={(e) => {
        if (!deep && e.button === 0 && !(e.target as Element).closest("button, select")) void getCurrentWindow().startDragging();
      }}
    >
      <div className="ambient" aria-hidden />
      {ripple > 0 && <div key={ripple} className="ripple" aria-hidden />}
      {phase === "safeguard" && (
        <div className="drain" style={{ animationDuration: `${settings.safeguard_seconds}s` }} aria-hidden />
      )}

      <nav className="controls">
        <button className="icon" onClick={() => act("start")} aria-label={running ? "Abandon block" : "Start block"} title={running ? "Abandon" : "Start"}>
          <Icon name={running ? "stop" : "play"} />
        </button>
        <button className="icon" onClick={() => act("restart")} disabled={!running} aria-label="I got distracted: restart" title={`Restart (${keyLabel(settings.keys.restart)})`}>
          <Icon name="restart" />
        </button>
        <span className="flex-1" />
        <button className="icon" onClick={() => act("dashboard")} aria-label="Tracking and settings" title="Tracking and settings">
          <Icon name="chart" />
        </button>
        <button className="icon" onClick={() => act("deep_focus")} aria-label={deep ? "Leave deep focus" : "Deep focus, full screen"} title={deep ? "Leave (Esc)" : `Deep focus (${keyLabel(settings.keys.deep_focus)})`}>
          <Icon name={deep ? "shrink" : "expand"} />
        </button>
        {!deep && <button className="icon" onClick={() => act("pin")} aria-pressed={settings.always_on_top} aria-label="Always on top" title="Always on top">
          <Icon name="pin" />
        </button>}
        {!deep && <button className="icon close" onClick={() => getCurrentWindow().close()} aria-label="Quit" title={running ? "Quit and abandon this block" : "Quit"}>
          <Icon name="close" />
        </button>}
      </nav>

      <div className="digits" role="timer">
        {clock(timer.remaining_secs)}
      </div>

      <footer className="status" aria-live="polite">
        {view.error ? (
          <span className="text-danger">{view.error}</span>
        ) : phase === "safeguard" ? (
          <span>
            Resetting in <b className="tabular-nums">{timer.safeguard_secs}s</b>. Press again to cancel
          </span>
        ) : phase === "completed" ? (
          <>
            <span>Rest a few minutes</span>
            <button className="pill" onClick={() => act("start")}>Next block</button>
            <button className="pill" onClick={() => invoke("dismiss")}>Done</button>
          </>
        ) : (
          <>
            {phase === "idle" ? <LengthPicker minutes={timer.target_minutes} /> : <span>{timer.target_minutes}m</span>}
            <span className="dots" role="img" aria-label={`${completed_today} blocks completed today`} title={`${completed_today} blocks today`}>
              {Array.from({ length: Math.min(completed_today, 8) }, (_, i) => <i key={i} />)}
              {completed_today > 8 && `+${completed_today - 8}`}
            </span>
          </>
        )}
      </footer>
    </main>
  );
}

/** Chooses the next block's length. It can't change once the block is running. */
function LengthPicker({ minutes }: { minutes: number }) {
  return (
    <span className="picker">
      <button className="pill" onClick={() => setTarget(minutes - 5)} disabled={minutes <= LENGTHS[0]} aria-label="5 minutes less">−</button>
      <select className="pill" value={minutes} onChange={(e) => setTarget(Number(e.target.value))} aria-label="Block length" title="Block length">
        {LENGTHS.map((m) => <option key={m} value={m}>{m} min</option>)}
      </select>
      <button className="pill" onClick={() => setTarget(minutes + 5)} disabled={minutes >= LENGTHS[LENGTHS.length - 1]} aria-label="5 minutes more">+</button>
    </span>
  );
}

/** Full-screen behavior. Returns whether the mouse moved recently, to show the controls. */
function useDeepFocus(deep: boolean, phase: View["timer"]["phase"], running: boolean) {
  const [awake, setAwake] = useState(false);

  useEffect(() => {
    if (!deep) return;
    let timeout: number | undefined;
    const wake = () => {
      setAwake(true);
      clearTimeout(timeout);
      timeout = window.setTimeout(() => setAwake(false), 2500);
    };
    window.addEventListener("mousemove", wake);
    return () => {
      clearTimeout(timeout);
      window.removeEventListener("mousemove", wake);
    };
  }, [deep]);

  useEffect(() => {
    // During the safeguard countdown Esc means cancel, not leave.
    if (!deep || phase === "safeguard") return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !e.repeat) void act("deep_focus");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [deep, phase]);

  useEffect(() => {
    // Keep the display from turning off over a block nobody is touching the mouse for.
    if (!deep || !running) return;
    const lock = navigator.wakeLock?.request("screen").catch(() => undefined);
    return () => void lock?.then((l) => l?.release());
  }, [deep, running]);

  return awake;
}
