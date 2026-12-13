import { afterEach, describe, expect, it, vi } from "vitest";
import { arcade, currentAnswer, debugOn, instrument, makeHash, passwordMatches, square, tryToggle } from "./debug";
import { setEngine } from "./engine";
import type { CoreModule } from "../core/types";

/** The smallest stand-ins for the engines that `instrument` wraps. */
function fakeCore(): CoreModule {
  const names = ["Minesweeper", "Memory", "LightsOut", "Sliding", "Simon", "Klondike", "Snake", "Knight", "ChessPuzzle", "ChessGame"];
  const core: Record<string, unknown> = { version: "x" };
  for (const n of names) core[n] = class { constructor(public level: number, public seed: number) {} };
  core.Memory = class {
    constructor(public level: number) {}
    allFaces() { return new Uint8Array([1, 2, 1, 2]); } cells() { return new Uint8Array([0, 0, 0, 0]); } cols() { return 2; }
  };
  core.LightsOut = class {
    constructor(public level: number) {}
    solution() { return new Uint32Array([1, 3]); } cells() { return new Uint8Array([0, 1, 0, 1]); } size() { return 2; }
  };
  core.ChessPuzzle = class {
    constructor(public level: number) {}
    solutions() { return new Uint32Array([6, 21, 0]); } // knight g1 to f3
    board() { const b = new Uint8Array(64); b[6] = 2; return b; } fen() { return "fen-puzzle"; } status() { return 0; }
  };
  return core as unknown as CoreModule;
}

describe("debug mode", () => {
  afterEach(() => { vi.restoreAllMocks(); setEngine(undefined); debugOn.value = false; });

  it("names squares", () => {
    expect([square(0), square(12), square(63)]).toEqual(["a1", "e2", "h8"]);
  });

  it("only the password that made the hash matches, and each hash has its own salt", async () => {
    const stored = await makeHash("correct horse");
    expect(stored).toMatch(/^[0-9a-f]{32}:[0-9a-f]{64}$/);
    expect(await passwordMatches("correct horse", stored)).toBe(true);
    expect(await passwordMatches("correct horse ", stored)).toBe(false);
    expect(await passwordMatches("", stored)).toBe(false);
    expect(await makeHash("correct horse")).not.toBe(stored);
  });

  it("toggles with the right password, refuses the wrong one, and refuses everything when no hash is built in", async () => {
    const stored = await makeHash("pw");
    expect(await tryToggle("pw", stored)).toBe("Debug mode on.");
    expect(debugOn.value).toBe(true);
    expect(await tryToggle("pw", stored)).toBe("Debug mode off.");
    expect(debugOn.value).toBe(false);
    expect(await tryToggle("nope", stored)).toBe("Wrong password."); // takes about 0.8 s on purpose
    expect(debugOn.value).toBe(false);
    expect(await tryToggle("pw", undefined)).toMatch(/not set up/);
    expect(await tryToggle("pw", "")).toMatch(/not set up/);
    expect(debugOn.value).toBe(false);
  });

  it("the console command has no way to supply a hash, and with no build hash it stays off", async () => {
    vi.spyOn(console, "log").mockImplementation(() => {});
    instrument(fakeCore());
    expect(Object.keys((globalThis as { arcade?: object }).arcade ?? {})).toEqual(["toggleDebug"]);
    expect(await arcade.toggleDebug("anything")).toMatch(/not set up/);
    expect(debugOn.value).toBe(false);
  });

  it("describes the newest game and keeps constructed games working", async () => {
    const raw = fakeCore();
    const core = instrument(raw);
    const lo = new core.LightsOut(0, 1);
    expect(lo).toBeInstanceOf(raw.LightsOut as never);
    const loAnswer = await currentAnswer();
    expect(loAnswer.text).toContain("Press the 2 ringed cells");
    expect(loAnswer.marks.map((m) => [m.style, m.target])).toEqual([["press", { kind: "cell", i: 1 }], ["press", { kind: "cell", i: 3 }]]);
    new core.Memory(0, 1);
    const mem = await currentAnswer();
    expect(mem.text).toContain("2 pairs left");
    expect(mem.marks.length).toBe(4);
    // cards 0 and 2 are a pair: same colour and letter; 1 and 3 are another
    expect([mem.marks[0]!.hue, mem.marks[0]!.label]).toEqual([mem.marks[1]!.hue, mem.marks[1]!.label]);
    expect(mem.marks[0]!.hue).not.toBe(mem.marks[2]!.hue);
  });

  it("names the mating move and asks Stockfish at full strength, once per position", async () => {
    const core = instrument(fakeCore());
    new core.ChessPuzzle(2, 1);
    const asked: Array<{ fen: string; skill?: number; elo?: number; nodes: number }> = [];
    setEngine({ bestMove: async (fen, r) => { asked.push({ fen, skill: r.skill, elo: r.elo, nodes: r.nodes }); return "g1f3"; } });
    const a = await currentAnswer();
    expect(a.text).toContain("Mate in one: knight g1 to f3");
    expect(a.text).toContain("Stockfish: knight g1 to f3");
    expect(a.arrow).toEqual({ from: 6, to: 21 });
    expect(a.marks).toEqual([{ target: { kind: "square", sq: 6 }, style: "next" }]);
    await currentAnswer(); // the board did not change, so it is remembered
    expect(asked.length).toBe(1);
    expect(asked[0]).toMatchObject({ fen: "fen-puzzle", skill: 20, elo: undefined });
    expect(asked[0]!.nodes).toBeGreaterThan(10_000);
  });
});
