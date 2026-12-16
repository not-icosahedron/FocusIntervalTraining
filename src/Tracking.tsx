import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { clock, isPhone, type Day, type Stats } from "./api";

const CAP = 240;
const minutes = (d: Day) => Math.round(d.focus_seconds / 60);
const hm = (m: number) => (m < 60 ? `${m}m` : `${Math.floor(m / 60)}h ${m % 60}m`);
/** Parsed as local midnight, not UTC, so the label is the right day. */
const dayLabel = (date: string) =>
  new Date(`${date}T00:00`).toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric" });
const summary = (d: Day) =>
  `${dayLabel(d.date)}: ${hm(minutes(d))} focused, ${d.completed} completed, ${d.resets} resets, ${d.abandoned} abandoned`;

export function Tracking({ stats }: { stats: Stats }) {
  const today = stats.days[stats.days.length - 1];
  const total = minutes(today);
  const attempts = today.completed + today.resets;
  const capColor = total >= CAP ? "var(--danger)" : total >= CAP - 40 ? "var(--gold)" : "var(--accent)";

  return (
    <>
      <section className="card">
        <h2>Today</h2>
        <div className="flex items-baseline justify-between">
          <span className="text-5xl font-semibold">{hm(total)}</span>
          <span className="text-dim">of 4h daily limit</span>
        </div>
        <div
          className="mt-3 h-2 overflow-hidden rounded-full"
          style={{ background: `color-mix(in oklab, ${capColor} 22%, var(--card))` }}
          role="progressbar"
          aria-label="Deep focus today against the 4-hour limit"
          aria-valuenow={total}
          aria-valuemax={CAP}
        >
          <div className="h-full rounded-full" style={{ width: `${Math.min(100, (total / CAP) * 100)}%`, background: capColor }} />
        </div>
        {total >= CAP - 40 && (
          <p className="mt-2">
            {total >= CAP
              ? "You've reached about as much deep work as a day holds. Rest is the productive choice now."
              : `${hm(CAP - total)} left before the 4-hour limit. Consider winding down.`}
          </p>
        )}
        <dl className="mt-5 grid grid-cols-3 gap-4">
          <Stat label="Completed blocks" value={today.completed} />
          <Stat label="Distraction resets" value={today.resets} />
          <Stat label="Clean completion rate" value={attempts ? `${Math.round((today.completed / attempts) * 100)}%` : "–"} />
        </dl>
      </section>

      <FocusChart days={stats.days.slice(-14)} />
      <Heatmap days={stats.days} />
      <History stats={stats} />
    </>
  );
}

export function Stat({ label, value, note }: { label: string; value: string | number; note?: string }) {
  return (
    <div>
      <dt className="text-dim">{label}</dt>
      <dd className="text-2xl font-semibold">{value}</dd>
      {note && <dd className="text-[13px] text-dim">{note}</dd>}
    </div>
  );
}

function FocusChart({ days }: { days: Day[] }) {
  const [hover, setHover] = useState<Day | null>(null);
  const peak = Math.max(...days.map(minutes));
  const top = [60, 120, 240, 360, 480].find((t) => t >= peak) ?? Math.ceil(peak / 120) * 120;

  return (
    <section className="card">
      <h2>Focus minutes, last 14 days</h2>
      <p className="mb-3 min-h-5 text-dim">{hover ? summary(hover) : `${isPhone ? "Tap" : "Point at"} a day for details.`}</p>
      <div className="grid grid-cols-[auto_1fr] gap-x-3 text-[12px] text-dim">
        <div className="flex h-40 flex-col justify-between text-right tabular-nums">
          {[top, top / 2, 0].map((t) => (
            <span key={t} className="-my-2 leading-4">{t}</span>
          ))}
        </div>
        <div className="relative h-40">
          {[0, 50, 100].map((p) => (
            <div key={p} className="absolute inset-x-0 border-t border-line" style={{ top: `${p}%` }} />
          ))}
          <div className="absolute inset-0 flex">
            {days.map((d) => (
              <div
                key={d.date}
                className="flex flex-1 items-end justify-center rounded-sm hover:bg-line/40"
                role="img"
                aria-label={summary(d)}
                tabIndex={0}
                onMouseEnter={() => setHover(d)}
                onMouseLeave={() => setHover(null)}
                onFocus={() => setHover(d)}
                onBlur={() => setHover(null)}
              >
                <div className="w-1/2 max-w-6 rounded-t bg-accent" style={{ height: `${(minutes(d) / top) * 100}%` }} />
              </div>
            ))}
          </div>
          {top >= CAP && (
            <div className="pointer-events-none absolute inset-x-0 border-t-[1.5px] border-dashed border-dim" style={{ bottom: `${(CAP / top) * 100}%` }}>
              <span className="absolute -top-5 right-0 bg-card px-1">Daily limit 240</span>
            </div>
          )}
        </div>
        <span />
        <div className="mt-1 flex">
          {days.map((d) => (
            <span key={d.date} className="flex-1 text-center tabular-nums">{Number(d.date.slice(8))}</span>
          ))}
        </div>
      </div>
    </section>
  );
}

const STEPS = [0, 25, 50, 75, 100];
const shade = (step: number) => `color-mix(in oklab, var(--accent) ${step}%, var(--line))`;
/** Quarters of the 4-hour limit. Any focus at all shows as at least the first. */
const level = (m: number) => (m === 0 ? 0 : Math.min(4, Math.ceil(m / (CAP / 4))));

function Heatmap({ days }: { days: Day[] }) {
  return (
    <section className="card">
      <h2>Last 30 days</h2>
      <div className="grid grid-cols-[repeat(15,minmax(0,1fr))] gap-1">
        {days.map((d) => (
          <div key={d.date} role="img" aria-label={summary(d)} title={summary(d)} className="h-7 rounded" style={{ background: shade(STEPS[level(minutes(d))]) }} />
        ))}
      </div>
      <div className="mt-3 flex items-center gap-1 text-[12px] text-dim">
        <span className="mr-1">0m</span>
        {STEPS.map((s) => (
          <span key={s} className="h-3 w-5 rounded-sm" style={{ background: shade(s) }} />
        ))}
        <span className="ml-1">3h+</span>
      </div>
    </section>
  );
}

function History({ stats }: { stats: Stats }) {
  const [byDay, setByDay] = useState(false);
  const [message, setMessage] = useState("");
  const save = (format: string) =>
    invoke<boolean>("export", { format }).then(
      (saved) => setMessage(saved ? "Exported." : ""),
      (e) => setMessage(`Export failed: ${e}`),
    );
  const active = stats.days.filter((d) => d.completed || d.resets || d.abandoned).reverse();

  return (
    <section className="card">
      <div className="mb-3 flex flex-wrap items-center gap-2">
        <button className="btn" aria-pressed={!byDay} onClick={() => setByDay(false)} style={byDay ? undefined : { borderColor: "var(--accent)" }}>Session log</button>
        <button className="btn" aria-pressed={byDay} onClick={() => setByDay(true)} style={byDay ? { borderColor: "var(--accent)" } : undefined}>By day</button>
        <span role="status" className="flex-1 text-right text-dim">{message}</span>
        <button className="btn" onClick={() => save("csv")}>Export CSV</button>
        <button className="btn" onClick={() => save("json")}>Export JSON</button>
      </div>
      {stats.log.length === 0 ? (
        <p className="text-dim">Your completed blocks, resets and abandoned attempts will appear here.</p>
      ) : (
        <div className="max-h-80 overflow-y-auto">
          {byDay ? (
            <table className="data">
              <thead>
                <tr><th>Date</th><th>Focus</th><th>Completed</th><th>Resets</th><th>Abandoned</th></tr>
              </thead>
              <tbody>
                {active.map((d) => (
                  <tr key={d.date}><td>{dayLabel(d.date)}</td><td>{hm(minutes(d))}</td><td>{d.completed}</td><td>{d.resets}</td><td>{d.abandoned}</td></tr>
                ))}
              </tbody>
            </table>
          ) : (
            <table className="data">
              <thead>
                <tr><th>When</th><th>Interval</th><th>Outcome</th><th>Elapsed</th></tr>
              </thead>
              <tbody>
                {stats.log.map((e, i) => (
                  <tr key={i}>
                    <td>{new Date(e.at).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}</td>
                    <td>{e.target_minutes}m</td>
                    <td className="capitalize">{e.outcome}</td>
                    <td>{clock(e.elapsed_seconds)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}
    </section>
  );
}
