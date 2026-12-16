import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

// These mirror the serde types in src-tauri/src.
export type Action = "restart" | "start" | "pin" | "dashboard" | "deep_focus" | "cancel";
export type CueName = "start" | "consequence" | "restart" | "goal";
export type TimerCue = "started" | "reset" | "completed" | "abandoned";

export interface Settings {
  target_minutes: number;
  safeguard_enabled: boolean;
  safeguard_seconds: number;
  theme: string;
  low_motion: boolean;
  volume: number;
  muted: CueName[];
  always_on_top: boolean;
  keys: Record<Action, string>;
  global: Action[];
}

export interface View {
  timer: {
    phase: "idle" | "focusing" | "safeguard" | "completed";
    target_minutes: number;
    remaining_secs: number;
    safeguard_secs: number;
    resets: number;
  };
  completed_today: number;
  settings: Settings;
  hotkeys: { active: Action[]; failed: Partial<Record<Action, string>>; unavailable: string | null };
  error: string | null;
}

export interface Day {
  date: string;
  completed: number;
  abandoned: number;
  resets: number;
  focus_seconds: number;
}

export interface Stats {
  days: Day[];
  rungs: Record<number, { active_days: number; completed: number; clean: number; ready: boolean }>;
  day_streak: number;
  best_day_streak: number;
  clean_streak: number;
  best_clean_streak: number;
  badges: { name: string; hint: string; earned: boolean }[];
  log: {
    at: string;
    target_minutes: number;
    outcome: "completed" | "reset" | "abandoned";
    elapsed_seconds: number;
    resets_before_completion: number | null;
  }[];
  starting_minutes: number | null;
}

/** Every length a block can have, in minutes. Matches valid_target in settings.rs. */
export const LENGTHS = Array.from({ length: 18 }, (_, i) => (i + 1) * 5);

export const setTarget = (minutes: number) => invoke("set_target", { minutes });

export const act = (action: Action) => invoke("act", { action });

/** Subscribes for the component's lifetime. */
export function useTauriEvent<T>(name: string, handler: (payload: T) => void) {
  useEffect(() => {
    const off = listen<T>(name, (e) => handler(e.payload));
    return () => void off.then((f) => f());
  }, [name, handler]);
}

/** The live app state. Also applies the theme and the keys the OS doesn't deliver. */
export function useView(): View | null {
  const [view, setView] = useState<View | null>(null);
  useTauriEvent("view", setView);
  useEffect(() => void invoke<View>("view").then((v) => setView((now) => now ?? v)), []);

  const theme = view?.settings.theme;
  const still = view?.settings.low_motion;
  useEffect(() => {
    if (theme) document.documentElement.dataset.theme = theme;
    document.documentElement.toggleAttribute("data-still", still);
  }, [theme, still]);

  const keys = view?.settings.keys;
  const active = view?.hotkeys.active;
  useEffect(() => {
    if (!keys || !active) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.repeat) return;
      const pressed = comboOf(e);
      const action = (Object.keys(keys) as Action[]).find((a) => keys[a] === pressed);
      if (!action) return;
      e.preventDefault();
      if (!active.includes(action)) void act(action);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [keys, active]);

  return view;
}

/** A key press in the format settings are stored in, or null for a lone modifier. */
export function comboOf(e: KeyboardEvent): string | null {
  if (/^(Control|Alt|Shift|Meta|OS)/.test(e.code) || !e.code) return null;
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"];
  return [...mods.filter(Boolean), e.code].join("+");
}

/** The phone app: one window, no hotkeys, touch instead of hover. */
export const isPhone = navigator.userAgent.includes("Android");

const isMac = navigator.userAgent.includes("Mac");

export function keyLabel(combo: string): string {
  return combo
    .replace("Super", isMac ? "Cmd" : "Win")
    .replace(/\b(Key|Digit)(?=\w$)/, "")
    .replace("Escape", "Esc")
    .replaceAll("+", " + ");
}

export const clock = (secs: number) =>
  `${String(Math.floor(secs / 60)).padStart(2, "0")}:${String(secs % 60).padStart(2, "0")}`;
