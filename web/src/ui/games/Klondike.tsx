import { useRef, useState } from "preact/hooks";
import type { KlondikeApi } from "../../core/types";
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

  const done = () => { bump((n) => n + 1); if (g.status() === 1) onWin(); };

  /** `count` = how many cards a tap here would pick up (0 for an empty pile). */
  const tapPile = (id: number, count: number) => {
    if (sel && sel.from !== id && g.moveCards(sel.from, id, sel.count)) { setSel(null); return done(); }
    if (count === 0) return setSel(null);
    if (sel && sel.from === id && sel.count === count) {
      setSel(null);
      if (count === 1 && g.toFoundation(id)) return done();
      return;
    }
    setSel({ from: id, count });
  };

  const Card = ({ c, picked, onTap }: { c: number; picked?: boolean; onTap: () => void }) => (
    <button class={`pcard ${(Math.floor(c / 13) % 2) ? "red" : ""} ${picked ? "picked" : ""}`} aria-label={cardName(c)} onClick={onTap}>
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
              {g.stockLen() ? <button class="pcard back" aria-label="Stock" onClick={() => { setSel(null); g.draw(); done(); }} /> : <Slot label="Stock" onTap={() => { setSel(null); if (g.draw()) done(); }} />}
              <div class="waste">
                {shown.length ? shown.map((c, i) => (
                  <Card key={c} c={c} picked={sel?.from === WASTE && i === shown.length - 1} onTap={() => (i === shown.length - 1 ? tapPile(WASTE, 1) : undefined)} />
                )) : <Slot label="Waste" onTap={() => tapPile(WASTE, 0)} />}
              </div>
            </div>
            <div class="krow">
              {[0, 1, 2, 3].map((s) => {
                const p = Array.from(g.pile(FOUND + s));
                const top = p[p.length - 1];
                return top === undefined
                  ? <Slot key={s} label={`Foundation ${SUIT_NAMES[s]}`} onTap={() => tapPile(FOUND + s, 0)} />
                  : <Card key={s} c={top} picked={sel?.from === FOUND + s} onTap={() => tapPile(FOUND + s, 1)} />;
              })}
            </div>
          </div>
          <div class="kcols">
            {[0, 1, 2, 3, 4, 5, 6].map((i) => {
              const id = TABLEAU + i, up = Array.from(g.pile(id)), hid = g.hidden(id);
              return (
                <div class="kcol" key={i}>
                  {up.length === 0 && hid === 0 && <Slot label={`Empty column ${i + 1}`} onTap={() => tapPile(id, 0)} />}
                  {Array.from({ length: hid }, (_, j) => <div key={`h${j}`} class="pcard back stacked" aria-hidden="true" />)}
                  {up.map((c, j) => (
                    <div class="stacked" key={c}>
                      <Card c={c} picked={sel?.from === id && j >= up.length - sel.count} onTap={() => tapPile(id, up.length - j)} />
                    </div>
                  ))}
                </div>
              );
            })}
          </div>
        </div>
      </ZoomFrame>
      <p class="mut">Tap a card, then where it goes. Tap it again to send it to its foundation. Some deals cannot be won; use New board.</p>
    </div>
  );
}
