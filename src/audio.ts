import type { CueName, Settings } from "./api";

// Every cue is synthesized, so there are no assets to load. The device is only
// held open while a cue rings: the countdown itself is true silence.
let ctx: AudioContext | undefined;
let sleep: number | undefined;

/** One struck partial: instant attack, exponential decay. */
function strike(at: number, freq: number, gain: number, decay: number, out: AudioNode, type: OscillatorType = "sine", attack = 0.004) {
  const osc = ctx!.createOscillator();
  const env = ctx!.createGain();
  osc.type = type;
  osc.frequency.value = freq;
  env.gain.setValueAtTime(0.0001, at);
  env.gain.exponentialRampToValueAtTime(gain, at + attack);
  env.gain.exponentialRampToValueAtTime(0.0001, at + attack + decay);
  osc.connect(env).connect(out);
  osc.start(at);
  osc.stop(at + attack + decay + 0.05);
}

const cues: Record<CueName, (at: number, out: AudioNode) => void> = {
  // Marimba bar: a fundamental with its fourth partial.
  start(at, out) {
    strike(at, 523.25, 0.5, 0.9, out);
    strike(at, 523.25 * 3.93, 0.12, 0.18, out);
  },
  // The same bar tapped a fifth higher: short and crisp.
  restart(at, out) {
    strike(at, 783.99, 0.42, 0.6, out);
    strike(at, 783.99 * 3.93, 0.12, 0.12, out);
  },
  // Two damped low woodblock taps.
  consequence(at, out) {
    for (const [delay, freq] of [[0, 196], [0.15, 155]]) {
      strike(at + delay, freq, 0.7, 0.22, out, "triangle");
      strike(at + delay, freq * 2.7, 0.18, 0.06, out);
    }
  },
  // Singing bowl: inharmonic partials, each a slightly detuned pair so it beats slowly.
  goal(at, out) {
    for (const [ratio, gain, decay] of [[1, 0.28, 5], [1.5, 0.12, 4], [2.71, 0.1, 3], [5.1, 0.03, 1.5]]) {
      strike(at, 220 * ratio, gain, decay, out, "sine", 0.03);
      strike(at, 220 * ratio + 0.9, gain, decay, out, "sine", 0.03);
    }
  },
};

/** Plays cues, each at its offset in seconds. Muted ones are skipped. */
export async function play(settings: Settings, ...list: [CueName, number][]) {
  const audible = list.filter(([cue]) => !settings.muted.includes(cue));
  if (!audible.length || settings.volume === 0) return;
  ctx ??= new AudioContext();
  clearTimeout(sleep);
  sleep = window.setTimeout(() => void ctx?.suspend(), 7000);
  await ctx.resume();
  const master = ctx.createGain();
  master.gain.value = settings.volume;
  master.connect(ctx.destination);
  for (const [cue, offset] of audible) cues[cue](ctx.currentTime + 0.02 + offset, master);
}
