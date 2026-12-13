import type { CoreEvent, CoreModule, HintRequest, NetworkItem, StuckAdvice } from "../core/types";

/** A tiny JS stand-in for the Rust core: just enough protocol to test the transport and session code. */
export function makeFakeCore(log: string[] = [], opts: { noSlotData?: boolean; stuck?: StuckAdvice } = {}): CoreModule {
  class Room {
    slot = 1; team = 0; checked: number[] = []; missing: number[] = [10, 11, 12];
    apply(raw: string): CoreEvent[] {
      const out: CoreEvent[] = [];
      for (const p of JSON.parse(raw) as Array<Record<string, unknown>>) {
        switch (p.cmd) {
          case "RoomInfo": out.push({ kind: "room_info", seed_name: "S", games: ["G"], checksums: { G: "c1" }, password: false, hint_cost: 0 }); break;
          case "DataPackage": out.push({ kind: "data_package", games: [{ game: "G", checksum: "c1", json: "{}" }] }); break;
          case "Connected": out.push({ kind: "connected" }); break;
          case "ConnectionRefused": out.push({ kind: "refused", errors: p.errors as string[] }); break;
          case "LocationInfo": out.push({ kind: "location_info", items: p.locations as NetworkItem[] }); break;
          case "Retrieved": out.push({ kind: "hints_changed" }); break;
          case "ReceivedItems": out.push({ kind: "received_items", index: 0, items: p.items as NetworkItem[] }); break;
          case "RoomUpdate": {
            const ids = p.checked_locations as number[];
            this.checked = [...this.checked, ...ids]; this.missing = this.missing.filter((m) => !ids.includes(m));
            out.push({ kind: "checked_changed" }); break;
          }
        }
      }
      return out;
    }
    summary() { return { seed_name: "S", team: 0, slot: this.slot, players: [
      { slot: 1, name: "Alex", alias: "Alex", game: "G" }, { slot: 2, name: "Sam", alias: "Sam", game: "G" }], hint_points: 0, checked_count: 0, missing_count: 3, hint_count: 0, connected: true }; }
    isChecked(id: number) { return this.checked.includes(id); } isHinted() { return false; }
    checkedIds() { return this.checked; } missingIds() { return this.missing; }
    hintedLocations() { return []; } gameOf() { return "G"; } slotDataJson() { return opts.noSlotData ? undefined : '{"v":1}'; }
  }
  class Store {
    games = new Set<string>();
    missingGames(g: string[]) { return g.filter((x) => !this.games.has(x)); }
    addGame(g: string) { this.games.add(g); log.push(`addGame:${g}`); }
    hasGame(g: string) { return this.games.has(g); }
    itemName(_g: string, id: number) { return id === 5 ? "Sword" : undefined; }
    locationName(_g: string, id: number) { return id === 77 ? "Chest" : undefined; }
    searchItems() { return []; } searchLocations() { return []; }
  }
  const picked: HintRequest[] = [];
  class Picker {
    status = new Map<number, unknown>(); unverified: number[] = [];
    constructor(public me: number) {}
    setName() {} setSlotStatus(slot: number, c: number[], m: number[] | null, h: number[]) { this.status.set(slot, { c, m, h }); }
    markUnverified(slot: number) { this.unverified.push(slot); log.push(`unverified:${slot}`); }
    setScoutResults() {}
    plan(r: HintRequest) { picked.push(r); return { use_connected: true, probe_slots: r.kind === "random" ? [2] : [], needs_scout: false }; }
    planWithIndex(r: HintRequest) { return this.plan(r); }
    scoutPlan() { return null; }
    pick(r: HintRequest) { return { kind: "locked" as const, target: { tier: "random" as const, finding_slot: "slot" in r ? r.slot : 1, location_id: 77, receiving_slot: null, item_id: null, item_flags: null } }; }
    pickWithIndex(r: HintRequest) { return this.pick(r); }
  }
  const core = {
    coreVersion: () => "fake",
    connectPacket: (name: string, _pw?: string, _uuid?: string, _major?: number, _minor?: number, tags: string[] = []) => JSON.stringify([{ cmd: "Connect", name, tags }]),
    getDataPackagePacket: (games: string[]) => JSON.stringify([{ cmd: "GetDataPackage", games }]),
    scoutsPacket: (ids: number[], flag: number) => JSON.stringify([{ cmd: "LocationScouts", locations: ids, create_as_hint: flag }]),
    scoutBatchCount: (n: number) => Math.ceil(n / 500),
    getPacket: (keys: string[]) => JSON.stringify([{ cmd: "Get", keys }]),
    setNotifyPacket: (keys: string[]) => JSON.stringify([{ cmd: "SetNotify", keys }]),
    locationChecksPacket: (ids: number[]) => JSON.stringify([{ cmd: "LocationChecks", locations: ids }]),
    statusUpdatePacket: (s: number) => JSON.stringify([{ cmd: "StatusUpdate", status: s }]),
    sayPacket: (t: string) => JSON.stringify([{ cmd: "Say", text: t }]),
    hintsKey: (t: number, s: number) => `_read_hints_${t}_${s}`,
    Store, Room, Picker,
    Index: {
      fromZip: () => {
        if (!opts.stuck) throw new Error("no");
        return { seedName: () => "", count: () => 1, itemIdsFor: () => [], stuckAdvice: (c: unknown, h: unknown) => { log.push(`stuck:${JSON.stringify([c, h])}`); return opts.stuck!; } };
      },
      fromZipSpoiler: () => { throw new Error("no"); },
    },
    Minesweeper: class {
      st = 0;
      constructor(public tier: number) {}
      reveal() { this.st = 1; } toggleFlag() {} chord() {}
      status() { return this.st; } cells() { return new Uint8Array(9).fill(this.st ? 0 : 9); }
      width() { return 3; } height() { return 3; } flagsLeft() { return 1; }
    },
    Memory: class {
      st = 0;
      flip() { this.st = 1; } resolve() {} needsResolve() { return false; }
      cells() { return new Uint8Array(4); } face() { return 255; } cols() { return 2; } rows() { return 2; }
      misses() { return 0; } maxMisses() { return 5; } status() { return this.st; }
    },
    LightsOut: class {
      st = 0; n = 0;
      press() { this.st = 1; this.n++; } cells() { return new Uint8Array(4).fill(this.st ? 0 : 1); }
      size() { return 2; } presses() { return this.n; } status() { return this.st; }
    },
    Sliding: class {
      st = 0;
      slide() { this.st = 1; return true; } cells() { return new Uint8Array([1, 2, 3, 0]); }
      size() { return 2; } moves() { return 0; } status() { return this.st; }
    },
    Simon: class {
      st = 0;
      pattern() { return new Uint8Array([0]); } input() { this.st = 1; return 1; }
      round() { return 1; } target() { return 1; } status() { return this.st; }
    },
    Klondike: class {
      st = 0;
      draw() { this.st = 1; return true; } moveCards(_f: number, to: number) { if (to === 8) { this.st = 1; return true; } return false; } canMove() { return false; } toFoundation() { return 0; }
      pile(id: number) { return id >= 5 ? new Uint8Array([id]) : new Uint8Array(); } hidden() { return 0; }
      stockLen() { return 24; } drawCount() { return 1; } passesLeft() { return -1; } moves() { return 0; } status() { return this.st; }
    },
    Snake: class {
      st = 0; ticks = 0; turns: number[] = [];
      turn(d: number) { this.turns.push(d); } tick() { if (++this.ticks >= 2) this.st = 1; }
      cells() { return new Uint8Array([2, 0, 0, 0, 0, 3, 0, 0, 0]); } width() { return 3; } height() { return 3; }
      score() { return 0; } target() { return 1; } status() { return this.st; }
    },
    Knight: class {
      st = 0;
      jump() { this.st = 1; return true; } undo() { return false; }
      order() { return new Uint16Array([1, 0, 0, 0]); } legal() { return new Uint32Array(this.st ? [] : [3]); }
      current() { return 0; } stuck() { return false; } size() { return 2; } steps() { return 1; } status() { return this.st; }
    },
    ChessPuzzle: class {
      st = 0; tries = 2;
      board() { const b = new Uint8Array(64); b[0] = 4; b[4] = 6; b[62] = 14; return b; }
      whiteToMove() { return true; }
      legalTargets(f: number) { return new Uint32Array(f === 0 && this.st === 0 ? [56, 8] : []); }
      tryMove(f: number, t: number) {
        if (f === 0 && t === 56) { this.st = 1; return 2; }
        if (f === 0 && t === 8) { if (--this.tries === 0) this.st = 2; return 1; }
        return 0;
      }
      triesLeft() { return this.tries; } inCheck() { return false; } lastFrom() { return -1; } lastTo() { return -1; } status() { return this.st; }
    },
    ChessGame: class {
      st = 0; moved = false;
      board() { const b = new Uint8Array(64); b[12] = 1; b[4] = 6; b[60] = 14; return b; }
      legalTargets(sq: number) { return new Uint32Array(sq === 12 && !this.moved ? [28] : []); }
      play(f: number, t: number) { if (f === 12 && t === 28 && !this.moved) { this.moved = true; return 1; } return 0; }
      bot() { this.st = 1; this.fallbackUsed = true; return 1; } // the fake bot walks into a loss, which exercises the async reply path
      fallbackUsed = false; lastBotMove: number[] = [];
      fen() { return "fake-fen"; }
      legalMoves() { return new Uint32Array([52, 36, 52, 44]); }
      botMove(f: number, t: number) { if (!this.moved || f !== 52 || (t !== 36 && t !== 44)) return 0; this.lastBotMove = [f, t]; this.st = 1; return 1; }
      resign() { this.st = 2; } playerToMove() { return !this.moved && this.st === 0; } inCheck() { return false; }
      lastFrom() { return -1; } lastTo() { return -1; } status() { return this.st; }
    },
    Party: { fromSlotData: (json: string) => {
      if (json === "") throw new Error("not party");
      let slot2Open = false; // item 9002 is "Unlock Slot 2"
      return {
        applyReceived: (ids: number[]) => { if (!slot2Open && ids.includes(9002)) { slot2Open = true; return [2]; } return []; },
        isOpen: (s: number) => s === 1 || slot2Open,
        view: () => ({ copies: 2, all_open: slot2Open, owners: [
          { owner: "Alex", slots: [{ slot: 1, open: true, weight: 10, complete_ids: [701, 702] }, { slot: 2, open: slot2Open, weight: 20, complete_ids: [711, 712] }],
            open_count: slot2Open ? 2 : 1, total_count: 2, open_weight: slot2Open ? 30 : 10, total_weight: 30 }] }),
      };
    } },
  };
  return core as unknown as CoreModule;
}
