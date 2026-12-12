import { useRef, useState } from "preact/hooks";
import type { LightsOutApi } from "../../core/types";
import { sfx } from "../../app/sound";
import { type GameProps, newSeed, ZoomFrame } from "./ZoomFrame";

/** Press a cell to toggle it and its four neighbours; turn every light off. */
export function LightsOut({ core, level, onWin }: GameProps) {
  const game = useRef<LightsOutApi>();
  const [, bump] = useState(0);
  if (!game.current) game.current = new core.LightsOut(level, newSeed());
  const g = game.current;
  const n = g.size();
  const press = (i: number) => { if (g.status() === 1) return; sfx("click"); g.press(i); bump((x) => x + 1); if (g.status() === 1) onWin(); };
  return (
    <div>
      <div class="row"><span class="stamp">Presses: {g.presses()}</span><span class="mut">Turn all lights off.</span></div>
      <ZoomFrame>
        <div class="board" style={{ gridTemplateColumns: `repeat(${n}, var(--cell))` }}>
          {Array.from(g.cells(), (c, i) => (
            <button key={i} class={`tile light ${c ? "on" : "off"}`} aria-label={c ? "Light on" : "Light off"} onClick={() => press(i)} />
          ))}
        </div>
      </ZoomFrame>
    </div>
  );
}
