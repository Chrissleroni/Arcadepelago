import { useEffect, useRef, useState } from "preact/hooks";
import type { SnakeApi } from "../../core/types";
import { sfx } from "../../app/sound";
import { type GameProps, newSeed, ZoomFrame } from "./ZoomFrame";

const TICK_MS = [170, 140, 115, 95]; // faster per level
const KEYS: Record<string, number> = { ArrowUp: 0, w: 0, ArrowRight: 1, d: 1, ArrowDown: 2, s: 2, ArrowLeft: 3, a: 3 };

/** Classic snake. The engine decides everything; this view runs the clock and sends turns. */
export function Snake({ core, level, onWin, onLose }: GameProps) {
  const game = useRef<SnakeApi>();
  const [, bump] = useState(0);
  const [running, setRunning] = useState(false);
  if (!game.current) game.current = new core.Snake(level, newSeed());
  const g = game.current;
  const swipe = useRef<{ x: number; y: number }>();

  // the clock
  useEffect(() => {
    if (!running) return;
    const id = window.setInterval(() => {
      const before = g.score();
      g.tick();
      if (g.score() > before) sfx("eat");
      bump((n) => n + 1);
      const s = g.status();
      if (s !== 0) { clearInterval(id); setRunning(false); if (s === 1) onWin(); else onLose?.(); }
    }, TICK_MS[level] ?? 120);
    return () => clearInterval(id);
  }, [running]);

  const steer = (dir: number) => { if (g.status() !== 0) return; g.turn(dir); setRunning(true); };

  // arrow keys / WASD
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      const d = KEYS[e.key.length === 1 ? e.key.toLowerCase() : e.key];
      if (d === undefined || (e.target instanceof HTMLElement && /^(INPUT|SELECT|TEXTAREA)$/.test(e.target.tagName))) return;
      e.preventDefault();
      steer(d);
    };
    window.addEventListener("keydown", down);
    return () => window.removeEventListener("keydown", down);
  }, []);

  const w = g.width(), cells = g.cells();
  return (
    <div>
      <div class="row">
        <span class="stamp">Apples: {g.score()} / {g.target()}</span>
        {!running && g.status() === 0 && <button onClick={() => setRunning(true)}>Start</button>}
        {g.status() === 2 && <span class="err">Crash. Start a new board.</span>}
      </div>
      <ZoomFrame>
        <div class="board snake" style={{ gridTemplateColumns: `repeat(${w}, var(--cell))` }}
             onPointerDown={(e) => { swipe.current = { x: e.clientX, y: e.clientY }; }}
             onPointerUp={(e) => {
               const s0 = swipe.current; swipe.current = undefined;
               if (!s0) return;
               const dx = e.clientX - s0.x, dy = e.clientY - s0.y;
               if (Math.max(Math.abs(dx), Math.abs(dy)) < 24) return;
               steer(Math.abs(dx) > Math.abs(dy) ? (dx > 0 ? 1 : 3) : (dy > 0 ? 2 : 0));
             }}>
          {Array.from(cells, (c, i) => <div key={i} class={`sn sn-${c}`}>{c === 3 ? "●" : ""}</div>)}
        </div>
      </ZoomFrame>
      <div class="dpad" role="group" aria-label="Steer">
        <button aria-label="Up" onClick={() => steer(0)}>▲</button>
        <button aria-label="Left" onClick={() => steer(3)}>◀</button>
        <button aria-label="Down" onClick={() => steer(2)}>▼</button>
        <button aria-label="Right" onClick={() => steer(1)}>▶</button>
      </div>
      <p class="mut">Arrow keys, WASD, swipe the board, or use the buttons.</p>
    </div>
  );
}
