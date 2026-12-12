import { useRef, useState } from "preact/hooks";
import type { ChessPuzzleApi } from "../../core/types";
import { sfx } from "../../app/sound";
import { ChessBoard } from "./ChessBoard";
import { type GameProps, newSeed } from "./ZoomFrame";

/** Mate in one: find the single move that checkmates. Wrong moves cost a try and are taken back. */
export function ChessPuzzle({ core, level, onWin, onLose }: GameProps) {
  const game = useRef<ChessPuzzleApi>();
  const [, bump] = useState(0);
  const [msg, setMsg] = useState("");
  if (!game.current) game.current = new core.ChessPuzzle(level, newSeed());
  const g = game.current;
  const side = useRef(g.whiteToMove()); // who is solving, fixed at the start (the board turns over after the mate)
  const white = side.current;
  const board = g.board();
  const over = g.status() !== 0;

  const move = (from: number, to: number) => {
    const r = g.tryMove(from, to, 0);
    if (r === 0) return;
    if (r === 2) { sfx("check"); setMsg("Checkmate!"); bump((n) => n + 1); return onWin(); }
    sfx("bad");
    setMsg("That is not mate. Look for a check that leaves no escape.");
    bump((n) => n + 1);
    if (g.status() === 2) onLose?.();
  };
  const kingSq = g.status() === 1 ? board.findIndex((p) => p === (white ? 14 : 6)) : -1; // the mated king
  return (
    <div>
      <div class="row">
        <span class="stamp">{white ? "White" : "Black"} to move: mate in one</span>
        <span class="mut">Tries left: {g.triesLeft()}</span>
      </div>
      <ChessBoard board={board} flipped={!white} checkSq={kingSq}
        last={g.lastFrom() >= 0 ? [g.lastFrom(), g.lastTo()] : null}
        targets={(sq) => (over || (board[sq]! > 8) === white || board[sq] === 0 ? [] : g.legalTargets(sq))}
        onMove={move} />
      {msg && <p class={g.status() === 2 ? "err" : "mut"} role="status">{g.status() === 2 ? "Out of tries. Start a new board." : msg}</p>}
    </div>
  );
}
