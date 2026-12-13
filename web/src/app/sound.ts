import { store as prefs } from "./storage";

/** Every sound is made on the spot with the Web Audio API, so there are no audio files to ship or license. */
export type Sfx = "click" | "flag" | "flip" | "place" | "move" | "capture" | "check" | "good" | "bad" | "eat" | "win" | "lose" | "unlock";

// [frequency Hz, start s, length s, wave, loudness]
type Tone = [number, number, number, OscillatorType?, number?];

const SOUNDS: Record<Sfx, Tone[]> = {
  click: [[620, 0, 0.04, "square", 0.05]],
  flag: [[440, 0, 0.05, "triangle", 0.1], [660, 0.05, 0.06, "triangle", 0.1]],
  flip: [[300, 0, 0.05, "triangle", 0.1], [420, 0.03, 0.05, "triangle", 0.08]],
  place: [[200, 0, 0.07, "sine", 0.18]],
  move: [[260, 0, 0.06, "triangle", 0.18], [190, 0.04, 0.07, "sine", 0.14]],
  capture: [[180, 0, 0.05, "sawtooth", 0.12], [120, 0.03, 0.1, "square", 0.12]],
  check: [[520, 0, 0.09, "square", 0.1], [700, 0.1, 0.12, "square", 0.1]],
  good: [[520, 0, 0.08, "sine", 0.15], [780, 0.08, 0.12, "sine", 0.15]],
  bad: [[200, 0, 0.14, "sawtooth", 0.1], [150, 0.1, 0.18, "sawtooth", 0.1]],
  eat: [[480, 0, 0.05, "square", 0.08], [720, 0.05, 0.07, "square", 0.08]],
  win: [[523, 0, 0.14, "triangle", 0.2], [659, 0.14, 0.14, "triangle", 0.2], [784, 0.28, 0.14, "triangle", 0.2], [1047, 0.42, 0.35, "triangle", 0.2]],
  // a lock clunking open, then a loud rising fanfare: meant to be heard from across the room
  unlock: [[98, 0, 0.2, "sawtooth", 0.3], [196, 0, 0.1, "square", 0.28], [523, 0.14, 0.12, "triangle", 0.34], [659, 0.26, 0.12, "triangle", 0.34],
    [784, 0.38, 0.12, "triangle", 0.34], [1047, 0.5, 0.12, "triangle", 0.34], [1319, 0.62, 0.6, "triangle", 0.36], [1568, 0.62, 0.6, "sine", 0.24], [2093, 0.76, 0.5, "sine", 0.16]],
  lose: [[392, 0, 0.18, "sawtooth", 0.12], [330, 0.18, 0.18, "sawtooth", 0.12], [262, 0.36, 0.4, "sawtooth", 0.12]],
};

/** Simon's four pads. */
export const PAD_NOTES = [330, 262, 392, 523];

let ctx: AudioContext | undefined;
let muted = prefs.get("sound") === "off";

export const isMuted = () => muted;
export function setMuted(m: boolean): void { muted = m; prefs.set("sound", m ? "off" : "on"); }

function audio(): AudioContext | undefined {
  if (typeof window === "undefined") return undefined;
  const AC = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!AC) return undefined;
  ctx ??= new AC();
  if (ctx.state === "suspended") void ctx.resume();
  return ctx;
}

function play(tones: Tone[]): void {
  if (muted) return;
  try {
    const c = audio();
    if (!c) return;
    const t0 = c.currentTime;
    for (const [freq, start, len, wave = "sine", gain = 0.15] of tones) {
      const osc = c.createOscillator(), g = c.createGain();
      osc.type = wave; osc.frequency.value = freq;
      g.gain.setValueAtTime(0.0001, t0 + start);
      g.gain.exponentialRampToValueAtTime(gain, t0 + start + 0.01);
      g.gain.exponentialRampToValueAtTime(0.0001, t0 + start + len);
      osc.connect(g); g.connect(c.destination);
      osc.start(t0 + start); osc.stop(t0 + start + len + 0.02);
    }
  } catch { /* sound is a nicety: never let it break a game */ }
}

export const sfx = (name: Sfx): void => play(SOUNDS[name]);
export const note = (freq: number, len = 0.3): void => play([[freq, 0, len, "sine", 0.2]]);
