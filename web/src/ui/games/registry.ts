import type { ComponentType } from "preact";
import { ChessPuzzle } from "./ChessPuzzle";
import { ChessVsBot } from "./ChessVsBot";
import { Klondike } from "./Klondike";
import { KnightTour } from "./KnightTour";
import { LightsOut } from "./LightsOut";
import { Memory } from "./Memory";
import { Minesweeper } from "./Minesweeper";
import { Simon } from "./Simon";
import { Snake } from "./Snake";
import { Sliding } from "./Sliding";
import type { GameProps } from "./ZoomFrame";

export type GameId = "minesweeper" | "memory" | "lightsout" | "sliding" | "simon" | "klondike" | "snake" | "knight" | "mate1" | "chess";
export type Level = 0 | 1 | 2 | 3;

export interface GameDef {
  id: GameId;
  name: string;
  blurb: string;
  /** Short size note for each level, shown on the buttons. */
  levels: [string, string, string, string];
  View: ComponentType<GameProps>;
}

/** Adding a game = one engine in core/src/games, one view here, one line below. */
export const GAMES: GameDef[] = [
  { id: "minesweeper", name: "Minesweeper", blurb: "Clear the field without hitting a mine.", levels: ["9×9", "16×16", "30×16", "30×24"], View: Minesweeper },
  { id: "memory", name: "Memory match", blurb: "Find every pair before you run out of misses.", levels: ["4×4", "6×6", "8×6", "8×8"], View: Memory },
  { id: "lightsout", name: "Lights Out", blurb: "Switch every light off. A press flips its neighbours too.", levels: ["4×4", "5×5", "6×6", "7×7"], View: LightsOut },
  { id: "sliding", name: "Sliding puzzle", blurb: "Slide the tiles into order.", levels: ["3×3", "4×4", "5×5", "6×6"], View: Sliding },
  { id: "simon", name: "Simon", blurb: "Repeat a growing pattern of pads.", levels: ["5 long", "8 long", "12 long", "16 long"], View: Simon },
  { id: "klondike", name: "Solitaire", blurb: "Klondike: build all four suits up from the aces.", levels: ["Draw 1", "Draw 3", "Draw 1, 3 redeals", "Draw 3, 3 redeals"], View: Klondike },
  { id: "snake", name: "Snake", blurb: "Eat the apples, do not hit the walls or yourself.", levels: ["8 apples", "15 apples", "25 apples", "40 apples"], View: Snake },
  { id: "knight", name: "Knight's tour", blurb: "Visit every square once with knight jumps.", levels: ["6×6", "8×8", "10×10", "12×12"], View: KnightTour },
  { id: "mate1", name: "Mate in one", blurb: "Find the move that checkmates. Harder levels hide it in quiet moves.", levels: ["Easy", "Medium", "Hard", "Expert"], View: ChessPuzzle },
  { id: "chess", name: "Chess vs bot", blurb: "A full game as white, no clock, against Stockfish turned down to four strengths. Checkmate it to win.", levels: ["Beginner bot", "Casual bot", "Club bot", "Strong bot"], View: ChessVsBot },
];

export const gameById = (id: string | null | undefined): GameDef => GAMES.find((g) => g.id === id) ?? GAMES[0]!;
