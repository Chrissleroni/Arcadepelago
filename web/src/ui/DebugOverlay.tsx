import { useEffect, useState } from "preact/hooks";
import type { Answer, Mark, Target } from "../app/debug";

/** The board element a mark belongs to, found in the page so the game components need no changes. */
function elementFor(t: Target): Element | null {
  if (t.kind === "cell") return document.querySelector(".board")?.children[t.i] ?? null;
  if (t.kind === "square") return document.querySelector(`.board [data-drop="${t.sq}"]`);
  return document.querySelectorAll(".simon .pad")[t.i] ?? null;
}

function markStyle(m: Mark): Record<string, string> {
  switch (m.style) {
    case "mine": return { background: "rgba(215,45,45,.30)", boxShadow: "inset 0 0 0 2px rgba(215,45,45,.55)", borderRadius: "4px" };
    case "press": return { boxShadow: "inset 0 0 0 3px rgba(255,190,30,.9)", background: "rgba(255,190,30,.14)", borderRadius: "30%" };
    case "pair": return { background: `hsla(${m.hue ?? 0},75%,50%,.28)`, boxShadow: `inset 0 0 0 2px hsla(${m.hue ?? 0},75%,40%,.55)`, borderRadius: "4px" };
    case "next": return { background: "rgba(35,165,95,.18)", boxShadow: "inset 0 0 0 3px rgba(35,165,95,.85)", borderRadius: "4px" };
  }
}

/**
 * Subtle marks drawn over the open game: shaded mines, ringed cells, matching colours, a green ring and an arrow
 * for the next move. It sits above the page, ignores the mouse, and follows the board as it scrolls or resizes.
 */
export function DebugOverlay({ answer }: { answer: Answer }) {
  const [, tick] = useState(0);
  useEffect(() => {
    const t = setInterval(() => tick((n) => n + 1), 250);
    const again = () => tick((n) => n + 1);
    window.addEventListener("resize", again);
    window.addEventListener("scroll", again, true);
    return () => { clearInterval(t); window.removeEventListener("resize", again); window.removeEventListener("scroll", again, true); };
  }, []);

  const boxes = answer.marks.flatMap((m, k) => {
    const el = elementFor(m.target);
    if (!el) return [];
    const r = el.getBoundingClientRect();
    return [{ m, k, r }];
  });
  const from = answer.arrow ? elementFor({ kind: "square", sq: answer.arrow.from })?.getBoundingClientRect() : undefined;
  const to = answer.arrow ? elementFor({ kind: "square", sq: answer.arrow.to })?.getBoundingClientRect() : undefined;
  const centre = (r: DOMRect) => [r.left + r.width / 2, r.top + r.height / 2] as const;

  return (
    <div data-debug-overlay aria-hidden="true" style={{ position: "fixed", inset: "0", pointerEvents: "none", zIndex: "40" }}>
      {boxes.map(({ m, k, r }) => (
        <div key={k} data-debug-mark={m.style}
          style={{ position: "fixed", left: `${r.left}px`, top: `${r.top}px`, width: `${r.width}px`, height: `${r.height}px`, ...markStyle(m) }}>
          {m.label && <span style={{ position: "absolute", right: "3px", bottom: "1px", font: "700 11px sans-serif", color: `hsl(${m.hue ?? 0},60%,22%)` }}>{m.label}</span>}
        </div>
      ))}
      {from && to && (() => {
        const [x1, y1] = centre(from), [x2, y2] = centre(to);
        const w = Math.max(5, from.width * 0.16);
        return (
          <svg data-debug-arrow style={{ position: "fixed", left: "0", top: "0", width: "100%", height: "100%", overflow: "visible" }}>
            <defs><marker id="dbg-head" viewBox="0 0 10 10" refX="6" refY="5" markerWidth="3.2" markerHeight="3.2" orient="auto"><path d="M0 0L10 5L0 10z" fill="rgba(35,165,95,.8)" /></marker></defs>
            <line x1={x1} y1={y1} x2={x2} y2={y2} stroke="rgba(35,165,95,.7)" stroke-width={w} stroke-linecap="round" marker-end="url(#dbg-head)" />
          </svg>
        );
      })()}
    </div>
  );
}
