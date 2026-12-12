/**
 * The chess opponent: Stockfish.js (lite, single-threaded, about 1.7 MB) running in a Web Worker and speaking UCI.
 * Strength comes from recipes measured with tools/calibrate_sf.py (gaps are Elo as Stockfish's own scale sees it):
 *   0 beginner: 55% are random, the rest Stockfish at its weakest setting   (about 1000 Elo below level 2)
 *   1 casual:   25% are random, the rest Stockfish at its weakest setting        (about 400 below level 2)
 *   2 club:     Stockfish limited to UCI_Elo 1320, its lowest rated setting                  (the reference)
 *   3 strong:   Stockfish limited to UCI_Elo 1800                                            (about 400-700 above level 2)
 * These are not human ratings: they are measured against each other, and 1320 on Stockfish's scale is only
 * roughly "club player".
 */
export interface Recipe {
  elo?: number;
  skill?: number;
  nodes: number;
  /** Chance (0..1) of playing a uniformly random legal move instead of asking Stockfish. */
  rand: number;
}

export const RECIPES: Recipe[] = [
  { skill: 0, nodes: 1, rand: 0.55 },
  { skill: 0, nodes: 1, rand: 0.25 },
  { elo: 1320, nodes: 1000, rand: 0 },
  { elo: 1800, nodes: 3000, rand: 0 },
];

export interface Engine {
  /** Best move for a position as a UCI string such as "e7e5" or "e7e8q". */
  bestMove(fen: string, recipe: Recipe): Promise<string>;
}

export function parseUci(uci: string): { from: number; to: number; promo: number } | undefined {
  const m = /^([a-h][1-8])([a-h][1-8])([nbrq])?$/.exec(uci);
  if (!m) return undefined;
  const sq = (s: string) => (s.charCodeAt(1) - 49) * 8 + (s.charCodeAt(0) - 97);
  return { from: sq(m[1]!), to: sq(m[2]!), promo: m[3] ? { n: 2, b: 3, r: 4, q: 5 }[m[3] as "n" | "b" | "r" | "q"] : 0 };
}

const WORKER_FILE = "stockfish/stockfish-19-lite-single.js";

/** The real engine. It starts on first use and is kept for the rest of the page's life. */
export class StockfishEngine implements Engine {
  private worker?: Worker;
  private ready?: Promise<void>;
  private listeners = new Set<(line: string) => void>();
  private configured = "";
  private queue: Promise<unknown> = Promise.resolve();

  constructor(private url: string = new URL(WORKER_FILE, document.baseURI).href) {}

  private send(cmd: string): void { this.worker!.postMessage(cmd); }

  private waitFor(match: RegExp, ms: number): Promise<string> {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => { this.listeners.delete(on); reject(new Error(`chess engine did not answer (${match})`)); }, ms);
      const on = (line: string) => { if (match.test(line)) { clearTimeout(timer); this.listeners.delete(on); resolve(line); } };
      this.listeners.add(on);
    });
  }

  private start(): Promise<void> {
    this.ready ??= (async () => {
      this.worker = new Worker(this.url);
      this.worker.onmessage = (e) => { for (const l of this.listeners) l(String(e.data)); };
      this.worker.onerror = (e) => { for (const l of this.listeners) l(`error ${e.message}`); };
      const ok = this.waitFor(/^uciok/, 20_000);
      this.send("uci");
      await ok;
      const rdy = this.waitFor(/^readyok/, 20_000);
      this.send("isready");
      await rdy;
    })().catch((e) => { this.ready = undefined; this.worker?.terminate(); this.worker = undefined; throw e; });
    return this.ready;
  }

  bestMove(fen: string, recipe: Recipe): Promise<string> {
    // one question at a time, so the options of one recipe never leak into another's search
    const job = this.queue.then(async () => {
      await this.start();
      const key = JSON.stringify([recipe.elo, recipe.skill]);
      if (key !== this.configured) {
        if (recipe.elo !== undefined) {
          this.send("setoption name UCI_LimitStrength value true");
          this.send(`setoption name UCI_Elo value ${recipe.elo}`);
        } else {
          this.send("setoption name UCI_LimitStrength value false");
          this.send(`setoption name Skill Level value ${recipe.skill ?? 0}`);
        }
        this.configured = key;
      }
      this.send(`position fen ${fen}`);
      const done = this.waitFor(/^bestmove /, 60_000);
      this.send(`go nodes ${recipe.nodes}`);
      return (await done).split(" ")[1] ?? "";
    });
    this.queue = job.catch(() => undefined);
    return job;
  }
}

let engine: Engine | undefined;
/** Swappable so tests (and a future different backend) need no Worker. */
export function getEngine(): Engine { return (engine ??= new StockfishEngine()); }
export function setEngine(e: Engine | undefined): void { engine = e; }
