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
import type { CoreModule } from "../core/types";
import { getEngine, parseUci, type Recipe } from "./engine";

const GAMES = ["Minesweeper", "Memory", "LightsOut", "Sliding", "Simon", "Klondike", "Snake", "Knight", "ChessPuzzle", "ChessGame"] as const;
type Name = (typeof GAMES)[number];

/* eslint-disable @typescript-eslint/no-explicit-any */
interface Live { name: Name; level: number; game: any }
let live: Live | undefined;

// Debug mode is a plain flag plus listeners. It deliberately does not use @preact/signals: importing that library
// changes how every component decides whether to redraw, which left the PartyLock panel showing stale data.
const listeners = new Set<() => void>();
let on = false;
export const debugOn = {
  get value(): boolean { return on; },
  set value(v: boolean) { on = v; for (const l of listeners) l(); },
};
export const subscribeDebug = (l: () => void): (() => void) => { listeners.add(l); return () => { listeners.delete(l); }; };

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

/** Where on the screen a mark goes: the n-th cell of the board, a chess square, or a Simon pad. */
export type Target = { kind: "cell"; i: number } | { kind: "square"; sq: number } | { kind: "pad"; i: number };
export interface Mark { target: Target; style: "mine" | "press" | "pair" | "next"; hue?: number; label?: string }
/** What debug mode knows about the open game: a line of text, shaded marks on the board, and a chess arrow. */
export interface Answer { text: string; marks: Mark[]; arrow?: { from: number; to: number } }

async function bestMove(g: any): Promise<{ text: string; from?: number; to?: number }> {
  const uci = await getEngine().bestMove(g.fen() as string, FULL_STRENGTH);
  const mv = parseUci(uci);
  if (!mv) return { text: "Stockfish has no move here (the game may be over)." };
  const piece = pieceName((g.board() as Uint8Array)[mv.from] ?? 0);
  return { text: `Stockfish: ${piece} ${square(mv.from)} to ${square(mv.to)}${mv.promo ? ` promoting to ${pieceName(mv.promo)}` : ""}`, from: mv.from, to: mv.to };
}

async function describe(l: Live): Promise<Answer> {
  const g = l.game;
  switch (l.name) {
    case "Minesweeper": {
      const mines = Array.from(g.mines() as Uint32Array);
      if (!mines.length) return { text: "Mines are placed on your first reveal. Reveal a square and they get shaded.", marks: [] };
      return { text: `${mines.length} mines, shaded red.`, marks: mines.map((i) => ({ target: { kind: "cell", i }, style: "mine" })) };
    }
    case "Memory": {
      const faces = Array.from(g.allFaces() as Uint8Array);
      const state = Array.from(g.cells() as Uint8Array);
      const byFace = new Map<number, number[]>();
      faces.forEach((f, i) => { if (state[i] !== 2) byFace.set(f, [...(byFace.get(f) ?? []), i]); });
      const marks: Mark[] = [];
      [...byFace.values()].forEach((cards, n) => {
        for (const i of cards) marks.push({ target: { kind: "cell", i }, style: "pair", hue: (n * 137) % 360, label: String.fromCharCode(65 + (n % 26)) });
      });
      return { text: `${byFace.size} pairs left: cards with the same colour and letter match.`, marks };
    }
    case "LightsOut": {
      const press = Array.from(g.solution() as Uint32Array);
      return { text: `Press the ${press.length} ringed cells, in any order.`, marks: press.map((i) => ({ target: { kind: "cell", i }, style: "press" })) };
    }
    case "Sliding": {
      const tiles = Array.from(g.solution() as Uint8Array);
      const cells = Array.from(g.cells() as Uint8Array);
      const at = tiles.length ? cells.indexOf(tiles[0]!) : -1;
      return {
        text: tiles.length ? `Slide tile ${tiles[0]} next (${tiles.length} moves to go; it works but it is not the shortest).` : "Solved.",
        marks: at >= 0 ? [{ target: { kind: "cell", i: at }, style: "next" }] : [],
      };
    }
    case "Simon": {
      const next = g.nextPad() as number;
      const seq = Array.from(g.full() as Uint8Array);
      return {
        text: `${next >= 0 ? `Next pad: ${PAD_NAMES[next]}. ` : ""}Whole pattern: ${seq.map((p) => PAD_NAMES[p] ?? p).join(" ")}`,
        marks: next >= 0 ? [{ target: { kind: "pad", i: next }, style: "next" }] : [],
      };
    }
    case "Knight": {
      const tour = Array.from(g.tour() as Uint32Array);
      if (!tour.length) return { text: "No tour found from here: undo a few jumps.", marks: [] };
      const mine = Array.from(g.order() as Uint16Array).map((step, sq) => [sq, step] as const).filter(([, s]) => s > 0).sort((a, b) => a[1] - b[1]);
      let keep = 0; // how many of your jumps this tour still agrees with
      for (const [sq, step] of mine) { if (tour[step - 1] === sq) keep = step; else break; }
      if (keep < mine.length) return { text: `Your last ${mine.length - keep} jumps lead to a dead end: undo them.`, marks: [] };
      const next = tour[mine.length];
      return { text: next === undefined ? "Tour complete." : "Jump to the marked square next.", marks: next === undefined ? [] : [{ target: { kind: "cell", i: next }, style: "next" }] };
    }
    case "ChessPuzzle": {
      const t = Array.from(g.solutions() as Uint32Array);
      const board = g.board() as Uint8Array;
      if (!t.length) return { text: "No mating move from here (it may already be solved).", marks: [] };
      const [from, to, promo] = [t[0]!, t[1]!, t[2]!];
      const mate = `Mate in one: ${pieceName(board[from]!)} ${square(from)} to ${square(to)}${promo ? ` promoting to ${pieceName(promo)}` : ""}`;
      const sf = await bestMove(g); // the arrow is the engine's mate; Stockfish is the second opinion in the text
      return { text: `${mate}\n${sf.text}`, marks: [{ target: { kind: "square", sq: from }, style: "next" }], arrow: { from, to } };
    }
    case "ChessGame": {
      if (g.status() !== 0) return { text: "The game is over.", marks: [] };
      if (!g.playerToMove()) return { text: "The bot is thinking…", marks: [] };
      const sf = await bestMove(g);
      return { text: sf.text, marks: sf.from === undefined ? [] : [{ target: { kind: "square", sq: sf.from }, style: "next" }], arrow: sf.from === undefined ? undefined : { from: sf.from, to: sf.to! } };
    }
    default:
      return { text: `${l.name} has no stored answer to show.`, marks: [] };
  }
}

/** Only these are worth remembering: Stockfish takes a second, and a knight's tour search is not free. */
function signature(l: Live): string | undefined {
  if (l.name === "ChessPuzzle" || l.name === "ChessGame") return `${l.game.fen()}|${l.game.status()}|${l.game.playerToMove?.() ?? ""}`;
  if (l.name === "Knight") return (l.game.order() as Uint16Array).join(",");
  return undefined;
}

let cache: { game: unknown; sig: string; answer: Answer } | undefined;

/** What the panel and the board overlay show for the game opened last. */
export async function currentAnswer(): Promise<Answer> {
  const l = live;
  if (!l) return { text: "Open a game and its answer shows here.", marks: [] };
  const sig = signature(l);
  if (sig !== undefined && cache && cache.game === l.game && cache.sig === sig) return cache.answer;
  const d = await describe(l);
  const answer = { ...d, text: `${l.name}: ${d.text}` };
  if (sig !== undefined) cache = { game: l.game, sig, answer };
  return answer;
}

/** The only thing reachable from the console. It always checks against the hash the site was built with. */
export const arcade = {
  toggleDebug: async (password: string): Promise<string> => {
    const msg = await tryToggle(password, import.meta.env.VITE_DEBUG_HASH as string | undefined);
    console.log(msg);
    return msg;
  },
};
