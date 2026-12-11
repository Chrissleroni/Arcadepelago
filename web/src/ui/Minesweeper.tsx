import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import type { CoreModule, MinesweeperApi } from "../core/types";

const LABEL = ["", "1", "2", "3", "4", "5", "6", "7", "8"];
const COLORS = ["", "#2563eb", "#15803d", "#dc2626", "#7c3aed", "#c2410c", "#0e7490", "#475569", "#64748b"];

interface Props { core: CoreModule; tier: 0 | 1 | 2; onWin: () => void; onLose: () => void }

/** All rules live in Rust; this draws `cells()` and forwards taps. Tap = reveal (or chord on a number), long-press / right-click = flag. */
export function Minesweeper({ core, tier, onWin, onLose }: Props) {
  const game = useRef<MinesweeperApi>();
  const [, bump] = useState(0);
  const seed = useMemo(() => Math.floor(Math.random() * 2 ** 32), []);
  if (!game.current) game.current = new core.Minesweeper(tier, seed);
  const g = game.current;
  const timer = useRef<number>();
  const longPressed = useRef(false);

  useEffect(() => () => clearTimeout(timer.current), []);
  const after = () => {
    bump((n) => n + 1);
    const s = g.status();
    if (s === 1) onWin(); else if (s === 2) onLose();
  };
  const w = g.width(), cells = g.cells();
  const act = (i: number, flag: boolean) => {
    if (g.status() !== 0) return;
    const x = i % w, y = Math.floor(i / w);
    const c = cells[i]!;
    if (flag) g.toggleFlag(x, y); else if (c >= 1 && c <= 8) g.chord(x, y); else g.reveal(x, y);
    after();
  };
  return (
    <div>
      <div class="row"><span class="stamp">Flags left: {g.flagsLeft()}</span></div>
      <div class="board" style={{ gridTemplateColumns: `repeat(${w}, 1fr)` }}>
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
    </div>
  );
}
