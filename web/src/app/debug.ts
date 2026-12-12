/**
 * Debug mode: type `arcade.toggleDebug("password")` in the browser console (F12). While it is on, a panel under
 * the game always shows the answer to the puzzle you have open (and Stockfish's best move on the chess boards).
 *
 * The password is not in the code. The build holds only a salted, slow hash of it (made by
 * web/scripts/make-debug-hash.mjs and given to the build as the GitHub secret DEBUG_HASH). Without that secret
 * the command refuses everything. This keeps friends out; it cannot stop someone who edits the site's own
 * JavaScript in their browser, because everything on a static site is in the browser.
 *
 * The games are not edited for this: `instrument` wraps the game constructors once, when the core loads, and
 * remembers the newest board. Answers come from small debug methods on the Rust engines.
 */
import { signal } from "@preact/signals";
import type { CoreModule } from "../core/types";
import { getEngine, parseUci, type Recipe } from "./engine";

const GAMES = ["Minesweeper", "Memory", "LightsOut", "Sliding", "Simon", "Klondike", "Snake", "Knight", "ChessPuzzle", "ChessGame"] as const;
type Name = (typeof GAMES)[number];

/* eslint-disable @typescript-eslint/no-explicit-any */
interface Live { name: Name; level: number; game: any }
let live: Live | undefined;

/** True while debug mode is on; the panel reads it. */
export const debugOn = signal(false);

/** Wraps the game constructors so the newest board is remembered, and publishes `window.arcade`. */
export function instrument(core: CoreModule): CoreModule {
  const out: Record<string, unknown> = { ...core };
  for (const name of GAMES) {
    const Ctor = core[name] as unknown as new (...args: number[]) => unknown;
    out[name] = new Proxy(Ctor, {
      construct(target, args) {
        const game = Reflect.construct(target, args);
        live = { name, level: Number(args[0]), game };
        return game;
      },
    });
  }
  (globalThis as any).arcade = arcade;
  return out as unknown as CoreModule;
}

// ---- the password -------------------------------------------------------------------------------

const ITERATIONS = 310_000;
const hex = (b: ArrayBuffer | Uint8Array) => Array.from(new Uint8Array(b), (x) => x.toString(16).padStart(2, "0")).join("");
const unhex = (s: string) => new Uint8Array((s.match(/../g) ?? []).map((h) => parseInt(h, 16)));

/** PBKDF2-SHA256 of the password, as "salt:hash" in hex. The same format web/scripts/make-debug-hash.mjs prints. */
export async function makeHash(password: string, salt: Uint8Array = crypto.getRandomValues(new Uint8Array(16))): Promise<string> {
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(password), "PBKDF2", false, ["deriveBits"]);
  const bits = await crypto.subtle.deriveBits({ name: "PBKDF2", hash: "SHA-256", salt: salt as BufferSource, iterations: ITERATIONS }, key, 256);
  return `${hex(salt)}:${hex(bits)}`;
}

export async function passwordMatches(password: string, stored: string | undefined): Promise<boolean> {
  const [salt, want] = (stored ?? "").split(":");
  if (!salt || !want || typeof crypto === "undefined" || !crypto.subtle) return false;
  const got = (await makeHash(password, unhex(salt))).split(":")[1]!;
  let diff = got.length ^ want.length; // compare everything, so a near miss takes as long as a far one
  for (let i = 0; i < got.length; i++) diff |= got.charCodeAt(i) ^ (want.charCodeAt(i) || 0);
  return diff === 0;
}

/** Turns debug mode on or off when the password fits. `stored` is injected by tests; the console command always uses the build's own. */
export async function tryToggle(password: unknown, stored: string | undefined): Promise<string> {
  if (!stored) return "Debug mode is not set up in this build.";
  if (typeof password !== "string" || !(await passwordMatches(password, stored))) {
    await new Promise((r) => setTimeout(r, 800)); // slow guessing down a little
    return "Wrong password.";
  }
  debugOn.value = !debugOn.value;
  return debugOn.value ? "Debug mode on." : "Debug mode off.";
}

// ---- the answers --------------------------------------------------------------------------------

const FILES = "abcdefgh";
export const square = (i: number) => FILES[i % 8]! + String(1 + (i >> 3));
const PIECES = ["", "pawn", "knight", "bishop", "rook", "queen", "king"];
const pieceName = (p: number) => PIECES[p & 7] ?? "piece";
const PAD_NAMES = ["Coral", "Sea", "Gold", "Plum"];

/** Stockfish with no strength limit, for "what is the real best move". */
export const FULL_STRENGTH: Recipe = { skill: 20, nodes: 300_000, rand: 0 };

/** Rows of a flat grid as text. */
export function grid(cells: ArrayLike<number>, width: number, cell: (v: number, i: number) => string): string {
  const rows: string[] = [];
  for (let i = 0; i < cells.length; i += width) {
    rows.push(Array.from({ length: Math.min(width, cells.length - i) }, (_, k) => cell(cells[i + k]!, i + k)).join(" "));
  }
  return rows.join("\n");
}

async function bestMoveText(g: any): Promise<string> {
  const fen = g.fen() as string;
  const uci = await getEngine().bestMove(fen, FULL_STRENGTH);
  const mv = parseUci(uci);
  if (!mv) return "Stockfish has no move here (the game may be over).";
  const piece = pieceName((g.board() as Uint8Array)[mv.from] ?? 0);
  return `Stockfish's best move: ${piece} ${square(mv.from)} to ${square(mv.to)}${mv.promo ? ` promoting to ${pieceName(mv.promo)}` : ""} (${uci})`;
}

async function describe(l: Live): Promise<string> {
  const g = l.game;
  switch (l.name) {
    case "Minesweeper": {
      const mines = new Set(Array.from(g.mines() as Uint32Array));
      if (!mines.size) return "Mines are placed on your first reveal. Reveal a square and they show here.";
      return `${mines.size} mines (* = mine)\n${grid(g.cells(), g.width(), (_, i) => (mines.has(i) ? "*" : "."))}`;
    }
    case "Memory": {
      const faces = Array.from(g.allFaces() as Uint8Array);
      const state = Array.from(g.cells() as Uint8Array);
      const left = new Map<number, number[]>();
      faces.forEach((f, i) => { if (state[i] !== 2) left.set(f, [...(left.get(f) ?? []), i]); });
      return `Same number = a pair (cards counted row by row from 0)\n${grid(faces, g.cols(), (v) => String(v).padStart(2, " "))}\nPairs left: ${[...left.values()].map((p) => p.join("+")).join("  ")}`;
    }
    case "LightsOut": {
      const press = new Set(Array.from(g.solution() as Uint32Array));
      return `Press ${press.size} cells (X), in any order\n${grid(g.cells(), g.size(), (_, i) => (press.has(i) ? "X" : "."))}`;
    }
    case "Sliding": {
      const tiles = Array.from(g.solution() as Uint8Array);
      return `Slide these tiles in order (${tiles.length} moves, correct but not the shortest)\n${tiles.join(" ")}`;
    }
    case "Simon": {
      const seq = Array.from(g.full() as Uint8Array);
      return `The whole pattern (${seq.length} pads)\n${seq.map((p) => PAD_NAMES[p] ?? p).join(" ")}`;
    }
    case "Knight": {
      const n = g.size() as number;
      const tour = Array.from(g.tour() as Uint32Array);
      if (!tour.length) return "No tour found from here: undo a few jumps.";
      const order = new Array<number>(n * n).fill(0);
      tour.forEach((sq, k) => { order[sq] = k + 1; });
      const mine = Array.from(g.order() as Uint16Array).map((step, sq) => [sq, step] as const).filter(([, s]) => s > 0).sort((a, b) => a[1] - b[1]);
      let keep = 0; // how many of your jumps this tour still agrees with
      for (const [sq, step] of mine) { if (tour[step - 1] === sq) keep = step; else break; }
      const advice = keep < mine.length ? `Undo ${mine.length - keep} jumps to rejoin this tour.` : "Your jumps so far fit this tour.";
      return `A complete tour (numbers = visiting order)\n${grid(order, n, (v) => String(v).padStart(3, " "))}\n${advice}`;
    }
    case "ChessPuzzle": {
      const t = Array.from(g.solutions() as Uint32Array);
      const board = g.board() as Uint8Array;
      const lines: string[] = [];
      for (let i = 0; i < t.length; i += 3) {
        const [from, to, promo] = [t[i]!, t[i + 1]!, t[i + 2]!];
        lines.push(`Mate in one: ${pieceName(board[from]!)} ${square(from)} to ${square(to)}${promo ? ` promoting to ${pieceName(promo)}` : ""}`);
      }
      return `${lines.length ? lines.join("\n") : "No mating move from here (it may already be solved)."}\n${await bestMoveText(g)}`;
    }
    case "ChessGame":
      return g.status() !== 0 ? "The game is over." : g.playerToMove() ? await bestMoveText(g) : "The bot is thinking…";
    default:
      return `${l.name} has no stored answer to show.`;
  }
}

/** Only these are worth remembering: Stockfish takes a second, and a knight's tour search is not free. */
function signature(l: Live): string | undefined {
  if (l.name === "ChessPuzzle" || l.name === "ChessGame") return `${l.game.fen()}|${l.game.status()}|${l.game.playerToMove?.() ?? ""}`;
  if (l.name === "Knight") return (l.game.order() as Uint16Array).join(",");
  return undefined;
}

let cache: { game: unknown; sig: string; text: string } | undefined;

/** The text the panel shows for the game opened last. */
export async function currentAnswer(): Promise<string> {
  const l = live;
  if (!l) return "Open a game and its answer shows here.";
  const sig = signature(l);
  if (sig !== undefined && cache && cache.game === l.game && cache.sig === sig) return cache.text;
  const text = `${l.name}\n${await describe(l)}`;
  if (sig !== undefined) cache = { game: l.game, sig, text };
  return text;
}

/** The only thing reachable from the console. It always checks against the hash the site was built with. */
export const arcade = {
  toggleDebug: async (password: string): Promise<string> => {
    const msg = await tryToggle(password, import.meta.env.VITE_DEBUG_HASH as string | undefined);
    console.log(msg);
    return msg;
  },
};
