// Contract test: runs the REAL wasm core (built by wasm-pack into web/pkg) and checks the exact JSON
// shapes the UI relies on. The fake core in the other tests cannot catch a shape mismatch, so this
// exists for that. It is skipped when web/pkg has not been built; CI builds it first.
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import type { CoreModule } from "./types";

const root = fileURLToPath(new URL("../../", import.meta.url));
const wasmPath = `${root}pkg/arcade_core_bg.wasm`;
const have = existsSync(wasmPath);

async function load(): Promise<CoreModule> {
  const mod = await import(/* @vite-ignore */ `${root}pkg/arcade_core.js`);
  mod.initSync({ module: readFileSync(wasmPath) });
  return mod as unknown as CoreModule;
}

const fx = (n: string) => `${root}../fixtures/${n}`;

describe.skipIf(!have)("real core contract", () => {
  it("search results are {id, name} objects with numeric ids", async () => {
    const core = await load();
    const store = new core.Store();
    const dp = JSON.parse(readFileSync(fx("AP_test.datapackage.json"), "utf8")).games["Yacht Dice"];
    store.addGame("Yacht Dice", "x", JSON.stringify(dp));
    const hits = store.searchItems("Yacht Dice", "dice", null, 5);
    expect(hits.length).toBeGreaterThan(0);
    for (const h of hits) { expect(typeof h.id).toBe("number"); expect(typeof h.name).toBe("string"); }
    expect(store.searchLocations("Yacht Dice", "", null, 3).length).toBe(3);
  });

  it("the stuck advice crosses the real WASM boundary with the shape the page reads", async () => {
    const core = await load();
    const idx = core.Index.fromZip(new Uint8Array(readFileSync(fx("AP_test.zip"))));
    const a = idx.stuckAdvice([[1, []], [2, []], [3, []], [4, []]], [[1, []]]);
    expect(a.status).toBe("ok");
    expect(a.sphere).toBe(1);
    expect(a.total_spheres).toBeGreaterThan(1);
    expect(a.games.length).toBeGreaterThan(0);
    expect(a.items.length).toBeLessThanOrEqual(8);
    expect(a.items.every((i) => i.location_id === null || i.hinted)).toBe(true);
  });

  it("an item picked from a real seed locks a target with numeric fields", async () => {
    const core = await load();
    const idx = core.Index.fromZip(new Uint8Array(readFileSync(fx("AP_test.zip"))));
    expect(idx.count()).toBeGreaterThan(0);
    const ids = idx.itemIdsFor(3);
    expect(ids.length).toBeGreaterThan(0);
    const picker = new core.Picker(1);
    for (const slot of [1, 2, 3, 4]) picker.setSlotStatus(slot, [], null, []);
    const req = { kind: "selected_item" as const, receiving_slot: 3, item_id: ids[0]! };
    const plan = picker.planWithIndex(req, idx);
    expect(Array.isArray(plan.probe_slots)).toBe(true);
    const r = picker.pickWithIndex(req, idx, 12345);
    expect(r.kind).toBe("locked");
    if (r.kind === "locked") {
      expect(typeof r.target.location_id).toBe("number");
      expect(typeof r.target.finding_slot).toBe("number");
      expect(r.target.receiving_slot).toBe(3);
    }
  });

  it("random requests and a missing-field request behave", async () => {
    const core = await load();
    const picker = new core.Picker(1);
    const r = picker.pick({ kind: "random", slot: 1 }, 1);
    expect(["locked", "no_candidates"]).toContain(r.kind);
    // The failure that shipped once: an undefined id must be an error, not silent.
    expect(() => picker.pick({ kind: "selected_item", receiving_slot: 1, item_id: undefined as unknown as number }, 1)).toThrow();
  });

  it("minesweeper hands back a typed array and a status", async () => {
    const core = await load();
    const g = new core.Minesweeper(0, 7);
    expect(g.cells()).toBeInstanceOf(Uint8Array);
    expect(g.width() * g.height()).toBe(g.cells().length);
    g.reveal(0, 0);
    expect([0, 1, 2]).toContain(g.status());
  });

  it("room.apply returns kind-tagged events", async () => {
    const core = await load();
    const room = new core.Room();
    const ev = room.apply(JSON.stringify([{ cmd: "RoomInfo", version: { major: 0, minor: 6, build: 0, class: "Version" }, seed_name: "S", games: ["G"], datapackage_checksums: { G: "c" }, password: false, hint_cost: 0, tags: [], permissions: {}, location_check_points: 1, generator_version: { major: 0, minor: 6, build: 0, class: "Version" }, time: 0, server_version: { major: 0, minor: 6, build: 0, class: "Version" } }]));
    expect(ev[0]?.kind).toBe("room_info");
  });

  it("the four new engines construct at every level and expose the shapes the views read", async () => {
    const core = await load();
    for (let level = 0; level < 4; level++) {
      const m = new core.Memory(level, 7);
      expect(m.cells()).toBeInstanceOf(Uint8Array);
      expect(m.cells().length).toBe(m.cols() * m.rows());
      expect(m.face(0)).toBe(255); // hidden cards never leak their face
      const l = new core.LightsOut(level, 7);
      expect(l.cells().length).toBe(l.size() ** 2);
      const sl = new core.Sliding(level, 7);
      expect(sl.cells().length).toBe(sl.size() ** 2);
      const si = new core.Simon(level, 7);
      expect(si.pattern()).toBeInstanceOf(Uint8Array);
      expect(si.pattern().length).toBeLessThan(si.target() + 1);
      expect(si.status()).toBe(0);
    }
  });

  it("solitaire, snake and knight's tour expose the shapes their views read", async () => {
    const core = await load();
    for (let level = 0; level < 4; level++) {
      const k = new core.Klondike(level, 5);
      expect(k.stockLen()).toBe(24);
      for (let c = 5; c <= 11; c++) { expect(k.pile(c).length).toBe(1); expect(k.hidden(c)).toBe(c - 5); }
      expect(typeof k.passesLeft()).toBe("number");
      const s = new core.Snake(level, 5);
      expect(s.cells().length).toBe(s.width() * s.height());
      const n = new core.Knight(level, 5);
      expect(n.order().length).toBe(n.size() ** 2);
      expect(n.legal().length).toBeGreaterThan(0);
    }
  });

  it("chess puzzles and chess games expose the shapes their views read", async () => {
    const core = await load();
    for (let level = 0; level < 4; level++) {
      const pz = new core.ChessPuzzle(level, 3);
      expect(pz.board().length).toBe(64);
      expect(pz.status()).toBe(0);
      expect(pz.triesLeft()).toBeGreaterThan(0);
      const side = pz.whiteToMove();
      // some piece of the side to move has a legal move
      const movable = Array.from({ length: 64 }, (_, sq) => sq).filter((sq) => pz.board()[sq]! > 0 && (pz.board()[sq]! < 8) === side && pz.legalTargets(sq).length);
      expect(movable.length).toBeGreaterThan(0);
      expect(pz.tryMove(0, 0, 0)).toBe(0); // an impossible move is just refused
      const g = new core.ChessGame(level, 3);
      expect(g.playerToMove()).toBe(true);
      expect(Array.from(g.legalTargets(12))).toEqual([20, 28]); // e2 pawn: e3 and e4
      expect(g.play(12, 28, 0) & 1).toBe(1);
      expect(g.playerToMove()).toBe(false);
      expect(g.bot() & 1).toBe(1);
      expect(g.lastFrom()).toBeGreaterThanOrEqual(0);
    }
  });

  it("the debug answers really solve their games", async () => {
    const core = await load();
    for (let level = 0; level < 4; level++) {
      const lo = new core.LightsOut(level, 5);
      for (const i of lo.solution()) lo.press(i);
      expect(lo.status()).toBe(1);

      const sl = new core.Sliding(level, 5);
      for (const tile of sl.solution()) sl.slide(Array.from(sl.cells()).indexOf(tile));
      expect(sl.status()).toBe(1);

      const si = new core.Simon(level, 5);
      const seq = Array.from(si.full());
      expect(seq.length).toBe(si.target());
      expect(si.nextPad()).toBe(seq[0]);
      // each round repeats the pattern from the start, one step longer than the last
      for (let round = 1; round <= seq.length; round++) for (const pad of seq.slice(0, round)) si.input(pad);
      expect(si.status()).toBe(1);

      const kn = new core.Knight(level, 5);
      const tour = Array.from(kn.tour());
      expect(tour.length).toBe(kn.size() * kn.size());
      for (const sq of tour.slice(1)) expect(kn.jump(sq)).toBe(true);
      expect(kn.status()).toBe(1);

      const mem = new core.Memory(level, 5);
      expect(mem.allFaces().length).toBe(mem.cells().length);

      const ms = new core.Minesweeper(level, 5);
      expect(ms.mines().length).toBe(0); // nothing is placed before the first reveal
      ms.reveal(0, 0);
      expect(ms.mines().length).toBeGreaterThan(0);

      const pz = new core.ChessPuzzle(level, 5);
      expect(pz.fen().split(" ").length).toBe(6);
      const t = Array.from(pz.solutions());
      expect(t.length % 3).toBe(0);
      expect(t.length).toBeGreaterThan(0);
      expect(pz.tryMove(t[0]!, t[1]!, t[2]!)).toBe(2);
    }
  });
});
