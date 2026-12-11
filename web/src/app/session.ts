import type { CoreModule, HintRequest, IndexApi, LockedTarget, NetworkItem, PartyApi, PickResult, PlayerSummary, StoreApi } from "../core/types";
import { ApClient, type ClientOptions } from "../net/client";
import type { SocketFactory } from "../net/socket";

export const ITEMS_ALL = 0b111;
export const ITEMS_NONE = 0;

export class Session {
  readonly store: StoreApi;
  main!: ApClient;
  index?: IndexApi;
  party?: PartyApi;
  partyClient?: ApClient;
  onChange: () => void = () => {};

  constructor(readonly core: CoreModule, private factory: SocketFactory, private url: string,
              private password: string | undefined, private cache: ClientOptions["cache"]) {
    this.store = new core.Store();
  }

  private options(name: string, tags: string[], itemsHandling: number, slotData: boolean, extra: Partial<ClientOptions> = {}): ClientOptions {
    return { name, password: this.password, tags, itemsHandling, slotData, cache: this.cache, ...extra };
  }

  /** Connects the main (playing) slot. */
  async connect(slotName: string): Promise<void> {
    this.main = new ApClient(this.core, this.store, this.factory, this.url,
      this.options(slotName, ["HintGame"], ITEMS_NONE, true, { onEvent: () => this.onChange() }));
    await this.main.connect();
    this.onChange();
  }

  /** Optional: also connects the PartyLock slot (items on, so unlocks arrive) for the side dock. */
  async connectParty(slotName: string): Promise<void> {
    this.partyClient?.close();
    this.party = undefined;
    const early: number[] = []; // items that arrive before the party state exists
    const c = new ApClient(this.core, this.store, this.factory, this.url,
      this.options(slotName, ["Tracker"], ITEMS_ALL, true, {
        onEvent: (e) => {
          if (e.kind === "received_items") {
            const ids = e.items.map((i) => i.item);
            if (this.party) this.party.applyReceived(ids); else early.push(...ids);
          }
          if (e.kind !== "room_info" && e.kind !== "data_package") this.onChange();
        },
      }));
    await c.connect();
    const sd = c.room.slotDataJson();
    let party: PartyApi;
    try { party = this.core.Party.fromSlotData(sd ?? ""); }
    catch { c.close(); throw new Error("That slot is not a PartyLock slot."); }
    if (early.length) party.applyReceived(early);
    this.partyClient = c;
    this.party = party;
    this.onChange();
  }

  disconnectParty(): void { this.partyClient?.close(); this.partyClient = undefined; this.party = undefined; this.onChange(); }

  get players(): PlayerSummary[] { return this.main.room.summary().players; }
  get mySlot(): number { return this.main.room.summary().slot; }
  playerName(slot: number): string { return this.players.find((p) => p.slot === slot)?.alias ?? `Slot ${slot}`; }

  loadZip(bytes: Uint8Array): void {
    try { this.index = this.core.Index.fromZip(bytes); }
    catch {
      this.index = this.core.Index.fromZipSpoiler(bytes, this.main.room.summary().seed_name, this.store,
        this.players.map((p) => ({ slot: p.slot, name: p.name, game: p.game })));
    }
    const want = this.main.room.summary().seed_name;
    if (this.index.seedName() && want && this.index.seedName() !== want) {
      this.index = undefined;
      throw new Error("That zip is from a different seed than this room.");
    }
  }

  private async slotClient(slot: number, tags: string[]): Promise<ApClient> {
    const name = this.players.find((p) => p.slot === slot)?.name;
    if (!name) throw new Error(`Unknown slot ${slot}`);
    const c = new ApClient(this.core, this.store, this.factory, this.url, this.options(name, tags, ITEMS_NONE, false, { timeoutMs: 8000 }));
    await c.connect();
    return c;
  }

  private async probe(slot: number): Promise<{ checked: number[]; missing: number[]; hinted: number[] }> {
    const c = await this.slotClient(slot, ["Tracker"]);
    try {
      const team = this.main.room.summary().team;
      c.send(this.core.getPacket([this.core.hintsKey(team, slot)]));
      await c.waitFor((e) => e.kind === "hints_changed", 2500).catch(() => undefined);
      return { checked: c.room.checkedIds(), missing: c.room.missingIds(), hinted: c.room.hintedLocations(slot) };
    } finally { c.close(); }
  }

  /** Picks and locks a target. Nothing about the item is shown by the caller until the win. */
  async pick(req: HintRequest): Promise<PickResult> {
    const me = this.mySlot;
    const picker = new this.core.Picker(me);
    for (const p of this.players) picker.setName(p.slot, p.alias);
    const plan = this.index ? picker.planWithIndex(req, this.index) : picker.plan(req);
    const room = this.main.room;
    if (plan.use_connected) picker.setSlotStatus(me, room.checkedIds(), room.missingIds(), room.hintedLocations(me));
    for (const slot of plan.probe_slots) {
      try { const s = await this.probe(slot); picker.setSlotStatus(slot, s.checked, s.missing, s.hinted); }
      catch { picker.markUnverified(slot); }
    }
    if (plan.needs_scout) {
      const sp = picker.scoutPlan(req);
      if (sp) {
        const c = sp.slot === me ? this.main : await this.slotClient(sp.slot, ["Tracker"]);
        try { picker.setScoutResults(await c.scout(sp.location_ids, 0)); } finally { if (c !== this.main) c.close(); }
      }
    }
    const seed = Math.floor(Math.random() * 2 ** 52);
    return this.index ? picker.pickWithIndex(req, this.index, seed) : picker.pick(req, seed);
  }

  /** After the win: create a real hint through a connection as the slot that owns the location. */
  async createHint(t: LockedTarget): Promise<{ synced: boolean; item?: NetworkItem; reason?: string }> {
    try {
      const c = t.finding_slot === this.mySlot ? this.main : await this.slotClient(t.finding_slot, ["HintGame"]);
      try {
        const [item] = await c.scout([t.location_id], 2);
        return item ? { synced: true, item } : { synced: false, reason: "The server returned nothing for that location." };
      } finally { if (c !== this.main) c.close(); }
    } catch (e) {
      return { synced: false, reason: e instanceof Error ? e.message : String(e) };
    }
  }

  close(): void { this.main?.close(); this.partyClient?.close(); }
}
