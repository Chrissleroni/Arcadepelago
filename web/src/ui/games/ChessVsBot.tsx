import { useEffect, useRef, useState } from "preact/hooks";
import type { ChessGameApi } from "../../core/types";
import { getEngine, parseUci, RECIPES } from "../../app/engine";
import { sfx } from "../../app/sound";
import { ChessBoard } from "./ChessBoard";
import { type GameProps, newSeed } from "./ZoomFrame";

const CAPTURE = 2, CHECK = 4;
const sound = (flags: number) => sfx(flags & CHECK ? "check" : flags & CAPTURE ? "capture" : "move");

/** A full game as white against the arcade bot, with no clock. Beat it by checkmate. */
export function ChessVsBot({ core, level, onWin, onLose }: GameProps) {
  const game = useRef<ChessGameApi>();
  const [, bump] = useState(0);
  const alive = useRef(true);
  const [note, setNote] = useState("");
  if (!game.current) game.current = new core.ChessGame(level, newSeed());
  const g = game.current;
  useEffect(() => () => { alive.current = false; }, []);

  const finished = () => {
    const s = g.status();
    if (s === 1) onWin(); else if (s === 2) onLose?.();
    return s !== 0;
  };
  const move = (from: number, to: number) => {
    const flags = g.play(from, to, 0);
    if (!flags) return;
    sound(flags);
    bump((n) => n + 1);
    if (finished()) return;
    void answer();
  };

  /** The bot's reply: sometimes a random move (weaker levels), otherwise Stockfish; the built-in engine is the fallback. */
  async function answer() {
    setNote("");
    const recipe = RECIPES[level] ?? RECIPES[2]!;
    let flags = 0;
    const pause = new Promise((r) => setTimeout(r, 350)); // let the player see their own move first
    if (Math.random() < recipe.rand) {
      const m = Array.from(g.legalMoves());
      const i = 2 * Math.floor(Math.random() * (m.length / 2));
      if (m.length) flags = g.botMove(m[i]!, m[i + 1]!, 0);
    } else {
      try {
        const mv = parseUci(await getEngine().bestMove(g.fen(), recipe));
        if (mv) flags = g.botMove(mv.from, mv.to, mv.promo);
      } catch { setNote("Stockfish could not start here, so the simpler built-in opponent answered."); }
    }
    if (!flags) flags = g.bot(); // engine unavailable or its move refused
    await pause;
    if (!alive.current) return;
    if (flags) sound(flags);
    bump((n) => n + 1);
    finished();
  }

  const board = g.board();
  const status = g.status();
  const checkSq = g.inCheck() ? board.findIndex((p) => p === (g.playerToMove() ? 6 : 14)) : -1;
  return (
    <div>
      <div class="row">
        <span class="stamp">{status === 0 ? (g.playerToMove() ? (g.inCheck() ? "Your move: you are in check" : "Your move") : "Bot is thinking…") : "Game over"}</span>
        <button class="secondary" disabled={status !== 0} onClick={() => { g.resign(); bump((n) => n + 1); finished(); }}>Resign</button>
      </div>
      <ChessBoard board={board} checkSq={checkSq} last={g.lastFrom() >= 0 ? [g.lastFrom(), g.lastTo()] : null}
        targets={(sq) => (g.playerToMove() && board[sq]! > 0 && board[sq]! < 8 ? g.legalTargets(sq) : [])}
        onMove={move} />
      {note && <p class="mut" role="status">{note}</p>}
      {status === 3 && <p class="mut" role="status">A draw. It does not count as a win: start a new board.</p>}
      {status === 2 && <p class="err" role="status">The bot won this one. Start a new board.</p>}
      <p class="mut">You play white and there is no clock. Pawns promote to a queen. Drag a piece or tap it and then its square.</p>
    </div>
  );
}
