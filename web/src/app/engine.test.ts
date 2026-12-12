// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { parseUci, RECIPES, StockfishEngine } from "./engine";

/** A stand-in for the Stockfish worker that logs what it is sent and answers the way UCI engines do. */
class FakeWorker {
  static sent: string[] = [];
  onmessage: ((e: { data: string }) => void) | null = null;
  onerror: ((e: { message: string }) => void) | null = null;
  constructor(public url: string) { FakeWorker.sent = []; }
  postMessage(cmd: string) {
    FakeWorker.sent.push(cmd);
    const reply = (s: string) => setTimeout(() => this.onmessage?.({ data: s }), 0);
    if (cmd === "uci") reply("uciok");
    if (cmd === "isready") reply("readyok");
    if (cmd.startsWith("go ")) { reply("info depth 1"); reply("bestmove e7e5 ponder g1f3"); }
  }
  terminate() {}
}

afterEach(() => { vi.unstubAllGlobals(); });

describe("parseUci", () => {
  it("reads squares and promotions", () => {
    expect(parseUci("e7e5")).toEqual({ from: 52, to: 36, promo: 0 });
    expect(parseUci("a1h8")).toEqual({ from: 0, to: 63, promo: 0 });
    expect(parseUci("e7e8q")).toEqual({ from: 52, to: 60, promo: 5 });
    expect(parseUci("b2b1n")?.promo).toBe(2);
    expect(parseUci("(none)")).toBeUndefined();
    expect(parseUci("")).toBeUndefined();
  });
});

describe("recipes", () => {
  it("are four, weakest first, and only the lower two mix in random moves", () => {
    expect(RECIPES.length).toBe(4);
    expect(RECIPES.map((r) => r.rand > 0)).toEqual([true, true, false, false]);
    expect(RECIPES[0]!.rand).toBeGreaterThan(RECIPES[1]!.rand);
    expect(RECIPES[3]!.elo!).toBeGreaterThan(RECIPES[2]!.elo!);
  });
});

describe("StockfishEngine", () => {
  it("handshakes, sets the strength once, and returns the best move", async () => {
    vi.stubGlobal("Worker", FakeWorker);
    const e = new StockfishEngine("stockfish/test.js");
    expect(await e.bestMove("fen-1", RECIPES[2]!)).toBe("e7e5");
    expect(await e.bestMove("fen-2", RECIPES[2]!)).toBe("e7e5");
    const s = FakeWorker.sent;
    expect(s.slice(0, 2)).toEqual(["uci", "isready"]);
    expect(s).toContain("setoption name UCI_LimitStrength value true");
    expect(s).toContain("setoption name UCI_Elo value 1320");
    expect(s.filter((c) => c.startsWith("setoption name UCI_Elo")).length).toBe(1);
    expect(s).toContain("position fen fen-1");
    expect(s).toContain("go nodes 1000");
    expect(s.indexOf("position fen fen-2")).toBeGreaterThan(s.indexOf("position fen fen-1"));
  });

  it("switches to skill-level mode for the weakest recipes", async () => {
    vi.stubGlobal("Worker", FakeWorker);
    const e = new StockfishEngine("x.js");
    await e.bestMove("f", RECIPES[3]!);
    await e.bestMove("f", RECIPES[1]!);
    expect(FakeWorker.sent).toContain("setoption name UCI_LimitStrength value false");
    expect(FakeWorker.sent).toContain("setoption name Skill Level value 0");
    expect(FakeWorker.sent).toContain("go nodes 1");
  });

  it("answers overlapping questions one at a time, in order", async () => {
    vi.stubGlobal("Worker", FakeWorker);
    const e = new StockfishEngine("x.js");
    const [a, b] = await Promise.all([e.bestMove("first", RECIPES[2]!), e.bestMove("second", RECIPES[2]!)]);
    expect([a, b]).toEqual(["e7e5", "e7e5"]);
    const pos = FakeWorker.sent.filter((c) => c.startsWith("position"));
    expect(pos).toEqual(["position fen first", "position fen second"]);
  });

  it("rejects when the worker cannot be created, and can try again later", async () => {
    vi.stubGlobal("Worker", class { constructor() { throw new Error("blocked"); } });
    const e = new StockfishEngine("x.js");
    await expect(e.bestMove("f", RECIPES[2]!)).rejects.toThrow();
    vi.stubGlobal("Worker", FakeWorker);
    expect(await e.bestMove("f", RECIPES[2]!)).toBe("e7e5");
  });
});
