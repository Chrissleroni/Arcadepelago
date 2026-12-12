import { useRef, useState } from "preact/hooks";
import type { KnightApi } from "../../core/types";
import { sfx } from "../../app/sound";
import { type GameProps, newSeed, ZoomFrame } from "./ZoomFrame";

/** Visit every square once with knight jumps. Lit squares are the legal jumps; undo takes a jump back. */
export function KnightTour({ core, level, onWin }: GameProps) {
  const game = useRef<KnightApi>();
  const [, bump] = useState(0);
  if (!game.current) game.current = new core.Knight(level, newSeed());
  const g = game.current;
  const n = g.size();
  const order = g.order(), legal = new Set(g.legal()), cur = g.current();
  const jump = (i: number) => { if (g.jump(i)) { sfx("move"); bump((x) => x + 1); if (g.status() === 1) onWin(); } };
  return (
    <div>
      <div class="row">
        <span class="stamp">Squares: {g.steps()} / {n * n}</span>
        <button class="secondary" disabled={g.steps() <= 1} onClick={() => { sfx("flip"); g.undo(); bump((x) => x + 1); }}>Undo</button>
        {g.stuck() && <span class="err">Dead end. Undo a few jumps.</span>}
      </div>
      <ZoomFrame>
        <div class="board chess" style={{ gridTemplateColumns: `repeat(${n}, var(--cell))` }}>
          {Array.from(order, (o, i) => {
            const light = ((i % n) + Math.floor(i / n)) % 2 === 0;
            return (
              <button key={i} class={`tile sq ${light ? "light-sq" : "dark-sq"} ${i === cur ? "here" : ""} ${legal.has(i) ? "legal" : ""} ${o && i !== cur ? "seen" : ""}`}
                      aria-label={i === cur ? "Knight" : legal.has(i) ? "Legal jump" : o ? `Visited ${o}` : "Unvisited"}
                      disabled={!legal.has(i)} onClick={() => jump(i)}>
                {i === cur ? "♞" : o ? o : ""}
              </button>
            );
          })}
        </div>
      </ZoomFrame>
    </div>
  );
}
