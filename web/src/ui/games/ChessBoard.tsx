import { useState } from "preact/hooks";
import { beginDrag } from "./drag";
import { ZoomFrame } from "./ZoomFrame";

// piece kinds 1..6 = pawn, knight, bishop, rook, queen, king. The solid glyphs are used for both colours and
// painted with CSS; the trailing U+FE0E asks for text (not emoji) rendering.
const GLYPH = ["", "♟︎", "♞︎", "♝︎", "♜︎", "♛︎", "♚︎"];
const NAMES = ["", "pawn", "knight", "bishop", "rook", "queen", "king"];

export const squareName = (sq: number) => "abcdefgh"[sq % 8]! + String(Math.floor(sq / 8) + 1);
const isWhite = (p: number) => p > 0 && p < 8;

export interface ChessBoardProps {
  board: Uint8Array;
  /** Show black at the bottom. */
  flipped?: boolean;
  /** Legal destinations for the piece on a square (empty when it cannot move now). */
  targets: (sq: number) => ArrayLike<number>;
  onMove: (from: number, to: number) => void;
  last?: [number, number] | null;
  /** Square of a king in check, or -1. */
  checkSq?: number;
}

/** Drag a piece or tap it and then its destination. All rules come from the engine through `targets`. */
export function ChessBoard({ board, flipped = false, targets, onMove, last, checkSq = -1 }: ChessBoardProps) {
  const [sel, setSel] = useState(-1);
  const selTargets = new Set(sel >= 0 ? Array.from(targets(sel)) : []);

  const tap = (sq: number) => {
    if (sel >= 0 && selTargets.has(sq)) { setSel(-1); return onMove(sel, sq); }
    setSel(sel !== sq && targets(sq).length ? sq : -1);
  };
  const rows = Array.from({ length: 8 }, (_, r) => Array.from({ length: 8 }, (_, f) => (flipped ? r * 8 + (7 - f) : (7 - r) * 8 + f)));

  return (
    <ZoomFrame>
      <div class="board chessboard" role="grid" aria-label="Chess board">
        {rows.flat().map((sq, i) => {
          const p = board[sq] ?? 0, k = p & 7;
          const light = ((sq % 8) + Math.floor(sq / 8)) % 2 === 1;
          const movable = targets(sq).length > 0;
          return (
            <button key={sq} data-drop={sq} role="gridcell"
              class={`sq ${light ? "light-sq" : "dark-sq"} ${sel === sq ? "sel" : ""} ${selTargets.has(sq) ? "dest" : ""} ${last && (last[0] === sq || last[1] === sq) ? "lastmv" : ""} ${checkSq === sq ? "incheck" : ""}`}
              aria-label={p ? `${squareName(sq)} ${isWhite(p) ? "white" : "black"} ${NAMES[k]}` : squareName(sq)}
              onClick={() => tap(sq)}>
              {i % 8 === 0 && <i class="rk">{Math.floor(sq / 8) + 1}</i>}
              {Math.floor(i / 8) === 7 && <i class="fl">{"abcdefgh"[sq % 8]}</i>}
              {p ? (
                <span class={`pc ${isWhite(p) ? "w" : "b"} ${movable ? "draggable" : ""}`}
                  onPointerDown={(e) => {
                    if (!movable) return;
                    const el = e.currentTarget as HTMLElement;
                    beginDrag(e as unknown as PointerEvent, {
                      data: sq, nodes: () => [el], onStart: () => setSel(sq),
                      onDrop: (t, from) => {
                        const to = t ? Number(t.dataset.drop) : -1;
                        if (to >= 0 && Array.from(targets(from)).includes(to)) { setSel(-1); onMove(from, to); }
                      },
                    });
                  }}>{GLYPH[k]}</span>
              ) : null}
            </button>
          );
        })}
      </div>
    </ZoomFrame>
  );
}
