import { useEffect, useRef, useState } from "preact/hooks";
import type { MemoryApi } from "../../core/types";
import { sfx } from "../../app/sound";
import { type GameProps, newSeed, ZoomFrame } from "./ZoomFrame";

const FACES = ["🐙","🦀","🐠","🐢","🐬","🐳","🦈","🦑","🪸","🐚","⚓","⛵","🧭","🗺️","🏝️","🌴","🥥","🍍","🦜","🦩","🐊","🦞","🦐","🪼","🌋","⛰️","🌅","🌙","⭐","🔥","💎","🏴‍☠️"];

/** Flip two cards; a mismatch is shown briefly, then the engine turns it back (`resolve`). */
export function Memory({ core, level, onWin, onLose }: GameProps) {
  const game = useRef<MemoryApi>();
  const [, bump] = useState(0);
  if (!game.current) game.current = new core.Memory(level, newSeed());
  const g = game.current;
  const timer = useRef<number>();
  useEffect(() => () => clearTimeout(timer.current), []);

  const flip = (i: number) => {
    if (g.status() !== 0 || g.needsResolve()) return;
    const matched = () => Array.from(g.cells()).filter((c) => c === 2).length;
    const before = matched();
    g.flip(i);
    sfx(matched() > before ? "good" : "flip");
    bump((n) => n + 1);
    const s = g.status();
    if (s === 1) return onWin();
    if (s === 2) return onLose?.();
    if (g.needsResolve()) timer.current = window.setTimeout(() => { sfx("bad"); g.resolve(); bump((n) => n + 1); const t = g.status(); if (t === 2) onLose?.(); }, 800);
  };
  const cells = g.cells();
  return (
    <div>
      <div class="row"><span class="stamp">Misses: {g.misses()} / {g.maxMisses()}</span>{g.status() === 2 && <span class="err">Out of misses. Start a new board.</span>}</div>
      <ZoomFrame>
        <div class="board" style={{ gridTemplateColumns: `repeat(${g.cols()}, var(--cell))` }}>
          {Array.from(cells, (c, i) => (
            <button key={i} class={`tile card-${c}`} aria-label={c === 0 ? "Face-down card" : `Card ${FACES[g.face(i)] ?? g.face(i)}`}
                    disabled={c === 2} onClick={() => flip(i)}>
              {c === 0 ? "" : FACES[g.face(i)] ?? String(g.face(i))}
            </button>
          ))}
        </div>
      </ZoomFrame>
    </div>
  );
}
