import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useState } from "react";
import { isPhone, useTauriEvent, type Stats, type View } from "./api";
import { Progression } from "./Progression";
import { SettingsPage } from "./SettingsPage";
import { Tracking } from "./Tracking";

const pages = ["Tracking", "Progression", "Settings"] as const;

async function toggle() {
  const w = getCurrentWindow();
  if (document.hasFocus()) return w.close();
  await w.unminimize();
  await w.setFocus();
}

export function Dashboard({ view }: { view: View }) {
  const [page, setPage] = useState<(typeof pages)[number]>("Tracking");
  const [stats, setStats] = useState<Stats | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => void invoke<Stats>("stats").then(setStats, (e) => setError(String(e))), []);
  useTauriEvent("cue", load);
  useTauriEvent("toggle-dashboard", toggle);
  useEffect(() => {
    load();
    window.addEventListener("focus", load); // catches midnight
    return () => window.removeEventListener("focus", load);
  }, [load]);

  return (
    <div className="flex h-full flex-col">
      <nav className="dashboard-tabs flex gap-1 border-b border-line px-5 pt-3">
        {isPhone && (
          <button onClick={() => history.back()} aria-label="Back to the timer" className="-ml-2 px-2 pb-2.5 pt-1 text-dim">
            <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
              <path d="M15 5l-7 7 7 7" />
            </svg>
          </button>
        )}
        {pages.map((p) => (
          <button
            key={p}
            onClick={() => setPage(p)}
            aria-current={p === page ? "page" : undefined}
            className={`-mb-px border-b-2 px-3 pb-2.5 pt-1 ${p === page ? "border-accent text-ink" : "border-transparent text-dim hover:text-ink"}`}
          >
            {p}
          </button>
        ))}
      </nav>
      <main className="flex-1 overflow-y-auto px-5 pb-16 pt-5">
        <div className="mx-auto flex max-w-3xl flex-col gap-4">
          {(error ?? view.error) && <p role="alert" className="text-danger">{error ?? view.error}</p>}
          {page === "Settings" && <SettingsPage view={view} />}
          {page === "Tracking" && stats && <Tracking stats={stats} />}
          {page === "Progression" && stats && <Progression stats={stats} target={view.settings.target_minutes} />}
        </div>
      </main>
    </div>
  );
}
