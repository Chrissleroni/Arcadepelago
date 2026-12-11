import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { store as prefs } from "../../app/storage";

export const BASE_CELL = 34; // px at 100%: the size that feels right for a 9x9 board
const MIN = 0.5, MAX = 2.5, STEP = 0.25;
const clamp = (z: number) => Math.min(MAX, Math.max(MIN, Math.round(z * 100) / 100));

/** Every grid game sits in this. Cells keep one size whatever the board size; the board scrolls and the player zooms. */
export function ZoomFrame({ children }: { children: ComponentChildren }) {
  const [zoom, setZoomState] = useState(clamp(Number(prefs.get("zoom")) || 1));
  const setZoom = (z: number) => { const c = clamp(z); setZoomState(c); prefs.set("zoom", String(c)); };
  return (
    <div>
      <div class="zoombar" role="group" aria-label="Zoom">
        <button class="icon" aria-label="Zoom out" disabled={zoom <= MIN} onClick={() => setZoom(zoom - STEP)}>−</button>
        <button class="icon" aria-label="Reset zoom" onClick={() => setZoom(1)}>{Math.round(zoom * 100)}%</button>
        <button class="icon" aria-label="Zoom in" disabled={zoom >= MAX} onClick={() => setZoom(zoom + STEP)}>+</button>
      </div>
      <div class="zoomframe" style={{ "--cell": `${Math.round(BASE_CELL * zoom)}px` }}
           onWheel={(e) => { if (e.ctrlKey) { e.preventDefault(); setZoom(zoom + (e.deltaY < 0 ? STEP : -STEP)); } }}>
        {children}
      </div>
    </div>
  );
}

export interface GameProps {
  core: import("../../core/types").CoreModule;
  level: 0 | 1 | 2 | 3;
  onWin: () => void;
  onLose?: () => void;
}

export const newSeed = () => Math.floor(Math.random() * 2 ** 32);
