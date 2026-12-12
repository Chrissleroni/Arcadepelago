import { useRef, useState } from "preact/hooks";
import type { SlidingApi } from "../../core/types";
import { sfx } from "../../app/sound";
import { type GameProps, newSeed, ZoomFrame } from "./ZoomFrame";

/** Slide tiles into the blank until they read in order. */
export function Sliding({ core, level, onWin }: GameProps) {
  const game = useRef<SlidingApi>();
  const [, bump] = useState(0);
  if (!game.current) game.current = new core.Sliding(level, newSeed());
  const g = game.current;
  const slide = (i: number) => { if (g.slide(i)) { sfx("move"); bump((x) => x + 1); if (g.status() === 1) onWin(); } };
  return (
    <div>
      <div class="row"><span class="stamp">Moves: {g.moves()}</span><span class="mut">Put the tiles in order, blank last.</span></div>
      <ZoomFrame>
        <div class="board" style={{ gridTemplateColumns: `repeat(${g.size()}, var(--cell))` }}>
          {Array.from(g.cells(), (t, i) => (
            <button key={i} class={`tile slide ${t === 0 ? "blank" : ""}`} aria-label={t === 0 ? "Blank" : `Tile ${t}`}
                    disabled={t === 0} onClick={() => slide(i)}>{t === 0 ? "" : t}</button>
          ))}
        </div>
      </ZoomFrame>
    </div>
  );
}
