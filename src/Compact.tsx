import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useRef, useState } from "react";
import { act, clock, keyLabel, useTauriEvent, type TimerCue, type View } from "./api";
import { play } from "./audio";
import { Icon } from "./icons";

export function Compact({ view }: { view: View }) {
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
      const s = current.current;
      if (cue === "started") void play(s, ["start", 0]);
      if (cue === "completed") void play(s, ["goal", 0]);
      if (cue === "reset") {
        // 0.5 s matches RESTART_DELAY in timer.rs.
        void play(s, ["consequence", 0], ["restart", 0.5]);
        setRipple((n) => n + 1);
      }
    }, []),
  );

  return (
    <main
      className="compact"
      data-phase={phase}
      onMouseDown={(e) => {
        if (e.button === 0 && !(e.target as Element).closest("button")) void getCurrentWindow().startDragging();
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
        <button className="icon" onClick={() => act("pin")} aria-pressed={settings.always_on_top} aria-label="Always on top" title="Always on top">
          <Icon name="pin" />
        </button>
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
            <span>{timer.target_minutes}m</span>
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
