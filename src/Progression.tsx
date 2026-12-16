import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import type { Stats } from "./api";
import { Stat } from "./Tracking";

const RUNGS = Array.from({ length: 18 }, (_, i) => (i + 1) * 5);
const NONE = { active_days: 0, completed: 0, clean: 0, ready: false };
const plural = (n: number, unit: string) => `${n} ${unit}${n === 1 ? "" : "s"}`;

export function Progression({ stats, target }: { stats: Stats; target: number }) {
  const [error, setError] = useState("");
  const setTarget = (minutes: number) =>
    invoke("set_target", { minutes }).then(() => setError(""), (e) => setError(String(e)));
  const here = stats.rungs[target] ?? NONE;
  const start = stats.starting_minutes ?? target;

  return (
    <>
      <section className="card">
        <h2>Your interval</h2>
        <div className="flex flex-wrap items-center gap-4">
          <span className="text-5xl font-semibold">{target}m</span>
          <span className="flex-1" />
          <button className="btn" disabled={target <= 5} onClick={() => setTarget(target - 5)}>−5 min</button>
          <button className="btn" style={{ borderColor: "var(--accent)" }} disabled={target >= 90} onClick={() => setTarget(target + 5)}>+5 min (Level up)</button>
        </div>
        {error && <p role="alert" className="mt-2 text-danger">{error}</p>}
        <p className="mt-3 text-dim">
          {here.ready && target < 90
            ? `You've practiced steadily at ${target}m. Ready to step up to ${target + 5}m?`
            : "Move up whenever this length feels comfortable. Two weeks is typical. A block already running keeps its length."}
        </p>
        <dl className="mt-5 grid grid-cols-3 gap-4">
          <Stat label={`Active days at ${target}m`} value={here.active_days} note="about 14 to adapt" />
          <Stat label="Clean blocks" value={here.clean} note="completed with no resets" />
          <Stat label="All completed" value={here.completed} />
        </dl>
      </section>

      <section className="card">
        <h2>Mastery ladder</h2>
        <ol className="flex h-36 items-end gap-1">
          {RUNGS.map((m) => {
            const rung = stats.rungs[m] ?? NONE;
            const current = m === target;
            const label = `${m} minutes: ${plural(rung.completed, "completed block")}${current ? ", current" : ""}${m === start ? ", where you started" : ""}`;
            return (
              <li key={m} className="flex-1" aria-current={current ? "step" : undefined} title={label}>
                <span className="sr-only">{label}</span>
                <div aria-hidden className="text-center text-[12px] tabular-nums" style={{ color: current ? "var(--ink)" : "var(--dim)", fontWeight: current ? 700 : 400 }}>{m}</div>
                <div
                  aria-hidden
                  className="rounded-t"
                  style={{
                    height: 10 + m,
                    background: current ? "var(--accent)" : rung.completed ? "color-mix(in oklab, var(--accent) 45%, var(--card))" : "var(--line)",
                    borderBottom: m === start ? "3px solid var(--gold)" : undefined,
                  }}
                />
              </li>
            );
          })}
        </ol>
        <p className="mt-3 text-[13px] text-dim">
          Bright: current. Muted: practiced. Gold base: where you started. 90 minutes is the summit.
        </p>
      </section>

      <section className="card">
        <h2>Streaks</h2>
        <dl className="grid grid-cols-2 gap-4">
          <Stat label="Days with a completed block" value={plural(stats.day_streak, "day")} note={`Longest ${plural(stats.best_day_streak, "day")}`} />
          <Stat label="Clean blocks in a row" value={plural(stats.clean_streak, "block")} note={`Longest ${plural(stats.best_clean_streak, "block")}`} />
        </dl>
      </section>

      <section className="card">
        <h2>Milestones</h2>
        <ul className="grid grid-cols-2 gap-x-6 gap-y-3">
          {stats.badges.map((b) => (
            <li key={b.name} className="flex items-center gap-3">
              <svg viewBox="0 0 24 24" width="26" height="26" fill="none" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" stroke={b.earned ? "var(--gold)" : "var(--dim)"} className="shrink-0" role="img" aria-label={b.earned ? "Earned" : "Not earned yet"}>
                <circle cx="12" cy="12" r="9.5" strokeDasharray={b.earned ? undefined : "2 4"} />
                {b.earned && <path d="M7.5 12.5l3 3 6-6.5" />}
              </svg>
              <div>
                <div className={b.earned ? "" : "text-dim"}>{b.name}</div>
                <div className="text-[13px] text-dim">{b.hint}</div>
              </div>
            </li>
          ))}
        </ul>
      </section>
    </>
  );
}
