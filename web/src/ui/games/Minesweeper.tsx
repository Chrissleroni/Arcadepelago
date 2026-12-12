import { useEffect, useRef, useState } from "preact/hooks";
import type { MinesweeperApi } from "../../core/types";
import { sfx } from "../../app/sound";
import { type GameProps, newSeed, ZoomFrame } from "./ZoomFrame";

const LABEL = ["", "1", "2", "3", "4", "5", "6", "7", "8"];
const COLORS = ["", "#2563eb", "#15803d", "#dc2626", "#7c3aed", "#c2410c", "#0e7490", "#475569", "#64748b"];

/** All rules live in Rust; this draws `cells()` and forwards taps. Tap = reveal (or chord on a number), long-press / right-click = flag. */
export function Minesweeper({ core, level, onWin, onLose }: GameProps) {
  const game = useRef<MinesweeperApi>();
  const [, bump] = useState(0);
  if (!game.current) game.current = new core.Minesweeper(level, newSeed());
  const g = game.current;
  const timer = useRef<number>();
  const longPressed = useRef(false);

  useEffect(() => () => clearTimeout(timer.current), []);
  const w = g.width(), cells = g.cells();
  const act = (i: number, flag: boolean) => {
    if (g.status() !== 0) return;
    const x = i % w, y = Math.floor(i / w);
    const c = cells[i]!;
    sfx(flag ? "flag" : "click");
    if (flag) g.toggleFlag(x, y); else if (c >= 1 && c <= 8) g.chord(x, y); else g.reveal(x, y);
    bump((n) => n + 1);
    const s = g.status();
    if (s === 1) onWin(); else if (s === 2) onLose?.();
  };
  return (
    <div>
      <div class="row"><span class="stamp">Flags left: {g.flagsLeft()}</span>{g.status() === 2 && <span class="err">Boom. Start a new board.</span>}</div>
      <ZoomFrame>
        <div class="board" style={{ gridTemplateColumns: `repeat(${w}, var(--cell))` }}>
          {Array.from(cells, (c, i) => (
            <div key={i} class={`cell ${c <= 8 ? "open" : ""} ${c === 11 || c === 12 ? "mine" : ""}`}
                 style={{ color: COLORS[c] }}
                 onClick={() => { if (longPressed.current) { longPressed.current = false; return; } act(i, false); }}
                 onContextMenu={(e) => { e.preventDefault(); act(i, true); }}
                 onPointerDown={() => { longPressed.current = false; timer.current = window.setTimeout(() => { longPressed.current = true; act(i, true); }, 450); }}
                 onPointerUp={() => clearTimeout(timer.current)}
                 onPointerLeave={() => clearTimeout(timer.current)}>
              {c >= 1 && c <= 8 ? LABEL[c] : c === 10 ? "⚑" : c === 11 || c === 12 ? "✹" : ""}
            </div>
          ))}
        </div>
      </ZoomFrame>
    </div>
  );
}
