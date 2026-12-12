import { useEffect, useRef, useState } from "preact/hooks";
import type { SimonApi } from "../../core/types";
import { note, PAD_NOTES } from "../../app/sound";
import { type GameProps, newSeed } from "./ZoomFrame";

const PADS = ["Coral", "Sea", "Gold", "Plum"];
const STEP_MS = 520;

/** Watch the pattern, repeat it. The pattern for a round is played from the engine; a wrong pad loses. */
export function Simon({ core, level, onWin, onLose }: GameProps) {
  const game = useRef<SimonApi>();
  const [, bump] = useState(0);
  const [lit, setLit] = useState<number | null>(null);
  const [showing, setShowing] = useState(true);
  if (!game.current) game.current = new core.Simon(level, newSeed());
  const g = game.current;
  const round = g.round();
  const timers = useRef<number[]>([]);
  const clear = () => { timers.current.forEach(clearTimeout); timers.current = []; };

  // Play the current round's pattern whenever the round changes.
  useEffect(() => {
    clear();
    setShowing(true);
    const p = Array.from(g.pattern());
    p.forEach((pad, i) => {
      timers.current.push(window.setTimeout(() => { setLit(pad); note(PAD_NOTES[pad] ?? 300, 0.3); }, 600 + i * STEP_MS));
      timers.current.push(window.setTimeout(() => setLit(null), 600 + i * STEP_MS + STEP_MS * 0.6));
    });
    timers.current.push(window.setTimeout(() => setShowing(false), 600 + p.length * STEP_MS));
    return clear;
  }, [round]);

  const press = (pad: number) => {
    if (showing || g.status() !== 0) return;
    setLit(pad);
    window.setTimeout(() => setLit(null), 180);
    note(PAD_NOTES[pad] ?? 300, 0.2);
    const r = g.input(pad);
    bump((n) => n + 1);
    if (r === 2) onLose?.();
    else if (g.status() === 1) onWin();
  };
  return (
    <div>
      <div class="row">
        <span class="stamp">Round {Math.min(round, g.target())} / {g.target()}</span>
        <span class="mut">{g.status() === 2 ? "" : showing ? "Watch…" : "Your turn"}</span>
        {g.status() === 2 && <span class="err">Wrong pad. Start a new game.</span>}
      </div>
      <div class="simon" role="group" aria-label="Pads">
        {PADS.map((name, i) => (
          <button key={name} class={`pad pad-${i} ${lit === i ? "lit" : ""}`} aria-label={`${name} pad`} disabled={showing || g.status() !== 0} onClick={() => press(i)} />
        ))}
      </div>
    </div>
  );
}
