const THRESHOLD = 6; // px of travel before a press becomes a drag

export interface DragOptions<T> {
  data: T;
  /** The element(s) being picked up; they are cloned into the floating ghost. */
  nodes: () => HTMLElement[];
  /** Called when the press turns into a real drag. */
  onStart?: () => void;
  /** Called on release with the nearest ancestor of the drop point that has a data-drop attribute (or null). */
  onDrop: (target: HTMLElement | null, data: T) => void;
}

/**
 * Starts a drag from a pointerdown. A press that never moves is left alone, so a normal tap or click still
 * works; a real drag swallows the click that follows it. Mouse, touch and pen all arrive as pointer events.
 */
export function beginDrag<T>(e: PointerEvent, opts: DragOptions<T>): void {
  if (e.pointerType === "mouse" && e.button !== 0) return;
  const nodes = opts.nodes();
  if (!nodes.length) return;
  const first = nodes[0]!.getBoundingClientRect();
  const grab = { x: e.clientX - first.left, y: e.clientY - first.top };
  const start = { x: e.clientX, y: e.clientY };
  let ghost: HTMLElement | undefined;

  const place = (x: number, y: number) => {
    if (ghost) { ghost.style.left = `${x - grab.x}px`; ghost.style.top = `${y - grab.y}px`; }
  };
  const move = (ev: PointerEvent) => {
    if (!ghost) {
      if (Math.hypot(ev.clientX - start.x, ev.clientY - start.y) < THRESHOLD) return;
      ghost = document.createElement("div");
      ghost.className = "drag-ghost";
      ghost.style.cssText = "position:fixed;z-index:1000;pointer-events:none;opacity:.92;filter:drop-shadow(0 6px 8px rgba(0,0,0,.35))";
      for (const n of nodes) {
        const c = n.cloneNode(true) as HTMLElement;
        const r = n.getBoundingClientRect();
        // sizes come from CSS variables that do not exist out on <body>, so pin them
        c.style.width = `${r.width}px`; c.style.height = `${r.height}px`; c.style.fontSize = getComputedStyle(n).fontSize;
        ghost.appendChild(c);
      }
      document.body.appendChild(ghost);
      opts.onStart?.();
    }
    place(ev.clientX, ev.clientY);
  };
  const end = (ev: PointerEvent) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", cancel);
    if (!ghost) return;
    ghost.remove();
    // the click that follows a drag belongs to the drag, not to whatever is under the pointer
    const swallow = (c: Event) => { c.stopPropagation(); c.preventDefault(); };
    window.addEventListener("click", swallow, { capture: true, once: true });
    setTimeout(() => window.removeEventListener("click", swallow, true), 50);
    const under = typeof document.elementFromPoint === "function" ? document.elementFromPoint(ev.clientX, ev.clientY) : null;
    opts.onDrop((under?.closest?.("[data-drop]") as HTMLElement | null) ?? null, opts.data);
  };
  const cancel = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", cancel);
    ghost?.remove();
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", cancel);
}
