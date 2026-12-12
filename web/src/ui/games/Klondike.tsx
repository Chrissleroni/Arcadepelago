import { useRef, useState } from "preact/hooks";
import type { KlondikeApi } from "../../core/types";
import { sfx } from "../../app/sound";
import { beginDrag } from "./drag";
import { type GameProps, newSeed, ZoomFrame } from "./ZoomFrame";

const RANKS = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];
const SUITS = ["♠", "♥", "♣", "♦"];
const SUIT_NAMES = ["spades", "hearts", "clubs", "diamonds"];
const WASTE = 0, FOUND = 1, TABLEAU = 5;
const cardName = (c: number) => `${RANKS[c % 13]} of ${SUIT_NAMES[Math.floor(c / 13)]}`;

interface Sel { from: number; count: number }

/** Klondike. Tap a card to pick it up (a column card takes everything below it), tap where it goes.
 *  Tap a picked-up single card again to send it to its foundation. */
export function Klondike({ core, level, onWin }: GameProps) {
  const game = useRef<KlondikeApi>();
  const [, bump] = useState(0);
  const [sel, setSel] = useState<Sel | null>(null);
  if (!game.current) game.current = new core.Klondike(level, newSeed());
  const g = game.current;

  const done = (to = 0) => { sfx(to >= 1 && to <= 4 ? "good" : "place"); bump((n) => n + 1); if (g.status() === 1) onWin(); };

  /** `count` = how many cards a tap here would pick up (0 for an empty pile). */
  const tapPile = (id: number, count: number) => {
    if (sel && sel.from !== id && g.moveCards(sel.from, id, sel.count)) { setSel(null); return done(id); }
    if (count === 0) return setSel(null);
    if (sel && sel.from === id && sel.count === count) {
      setSel(null);
      if (count === 1) { const f = g.toFoundation(id); if (f) return done(f); }
      return;
    }
    setSel({ from: id, count });
  };

  /** Drag the card (and, in a column, every card below it) onto a pile marked data-drop. */
  const grab = (from: number, count: number) => (e: PointerEvent) => {
    const here = e.currentTarget as HTMLElement;
    const wrapper = here.closest(".stacked") as HTMLElement | null;
    const nodes = wrapper ? [wrapper, ...Array.from(wrapper.parentElement!.children).slice(Array.from(wrapper.parentElement!.children).indexOf(wrapper) + 1)] as HTMLElement[] : [here];
    beginDrag(e, {
      data: { from, count }, nodes: () => nodes, onStart: () => setSel(null),
      onDrop: (target, d) => {
        const to = target ? Number(target.dataset.drop) : -1;
        if (to >= 0 && g.moveCards(d.from, to, d.count)) done(to);
      },
    });
  };
  const Card = ({ c, picked, onTap, drag }: { c: number; picked?: boolean; onTap: () => void; drag?: (e: PointerEvent) => void }) => (
    <button class={`pcard draggable ${(Math.floor(c / 13) % 2) ? "red" : ""} ${picked ? "picked" : ""}`} aria-label={cardName(c)} onClick={onTap}
            onPointerDown={drag ? (e) => drag(e as unknown as PointerEvent) : undefined}>
      <span>{RANKS[c % 13]}</span><span>{SUITS[Math.floor(c / 13)]}</span>
    </button>
  );
  const Slot = ({ label, onTap }: { label: string; onTap: () => void }) => (
    <button class="pcard slot" aria-label={label} onClick={onTap}>{label === "Stock" ? "↻" : ""}</button>
  );

  const waste = Array.from(g.pile(WASTE));
  const shown = waste.slice(-g.drawCount());
  const passes = g.passesLeft();
  return (
    <div>
      <div class="row">
        <span class="stamp">Moves: {g.moves()}</span>
        <span class="mut">{passes < 0 ? "Unlimited redeals" : `Redeals left: ${passes}`}</span>
        <button class="secondary" disabled={!sel} onClick={() => setSel(null)}>Put down</button>
      </div>
      <ZoomFrame>
        <div class="klondike">
          <div class="ktop">
            <div class="krow">
              {g.stockLen() ? <button class="pcard back" aria-label="Stock" onClick={() => { setSel(null); g.draw(); sfx("flip"); bump((n) => n + 1); }} /> : <Slot label="Stock" onTap={() => { setSel(null); if (g.draw()) { sfx("flip"); bump((n) => n + 1); } }} />}
              <div class="waste">
                {shown.length ? shown.map((c, i) => (
                  <Card key={c} c={c} picked={sel?.from === WASTE && i === shown.length - 1} onTap={() => (i === shown.length - 1 ? tapPile(WASTE, 1) : undefined)} drag={i === shown.length - 1 ? grab(WASTE, 1) : undefined} />
                )) : <Slot label="Waste" onTap={() => tapPile(WASTE, 0)} />}
              </div>
            </div>
            <div class="krow">
              {[0, 1, 2, 3].map((s) => {
                const p = Array.from(g.pile(FOUND + s));
                const top = p[p.length - 1];
                return (
                  <div key={s} data-drop={FOUND + s}>
                    {top === undefined
                      ? <Slot label={`Foundation ${SUIT_NAMES[s]}`} onTap={() => tapPile(FOUND + s, 0)} />
                      : <Card c={top} picked={sel?.from === FOUND + s} onTap={() => tapPile(FOUND + s, 1)} drag={grab(FOUND + s, 1)} />}
                  </div>
                );
              })}
            </div>
          </div>
          <div class="kcols">
            {[0, 1, 2, 3, 4, 5, 6].map((i) => {
              const id = TABLEAU + i, up = Array.from(g.pile(id)), hid = g.hidden(id);
              return (
                <div class="kcol" key={i} data-drop={id}>
                  {up.length === 0 && hid === 0 && <Slot label={`Empty column ${i + 1}`} onTap={() => tapPile(id, 0)} />}
                  {Array.from({ length: hid }, (_, j) => <div key={`h${j}`} class="pcard back stacked" aria-hidden="true" />)}
                  {up.map((c, j) => (
                    <div class="stacked" key={c}>
                      <Card c={c} picked={sel?.from === id && j >= up.length - sel.count} onTap={() => tapPile(id, up.length - j)} drag={grab(id, up.length - j)} />
                    </div>
                  ))}
                </div>
              );
            })}
          </div>
        </div>
      </ZoomFrame>
      <p class="mut">Drag a card (or tap it, then tap where it goes). Tap it again to send it to its foundation. Some deals cannot be won; use New board.</p>
    </div>
  );
}
