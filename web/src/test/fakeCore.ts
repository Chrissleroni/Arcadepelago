import type { CoreEvent, CoreModule, HintRequest, NetworkItem } from "../core/types";

/** A tiny JS stand-in for the Rust core: just enough protocol to test the transport and session code. */
export function makeFakeCore(log: string[] = [], opts: { noSlotData?: boolean } = {}): CoreModule {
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
        }
      }
      return out;
    }
    summary() { return { seed_name: "S", team: 0, slot: this.slot, players: [
      { slot: 1, name: "Alex", alias: "Alex", game: "G" }, { slot: 2, name: "Sam", alias: "Sam", game: "G" }], hint_points: 0, checked_count: 0, missing_count: 3, hint_count: 0, connected: true }; }
    isChecked() { return false; } isHinted() { return false; }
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
    connectPacket: (name: string) => JSON.stringify([{ cmd: "Connect", name }]),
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
    Index: { fromZip: () => { throw new Error("no"); }, fromZipSpoiler: () => { throw new Error("no"); } },
    Minesweeper: class {
      st = 0;
      constructor(public tier: number) {}
      reveal() { this.st = 1; } toggleFlag() {} chord() {}
      status() { return this.st; } cells() { return new Uint8Array(9).fill(this.st ? 0 : 9); }
      width() { return 3; } height() { return 3; } flagsLeft() { return 1; }
    }, Party: { fromSlotData: (json: string) => {
      if (json === "") throw new Error("not party");
      return { applyReceived: () => [], isOpen: () => true, view: () => ({ copies: 2, all_open: false, owners: [
        { owner: "Alex", slots: [{ slot: 1, open: true, weight: 10 }, { slot: 2, open: false, weight: 20 }], open_count: 1, total_count: 2, open_weight: 10, total_weight: 30 }] }) };
    } },
  };
  return core as unknown as CoreModule;
}
