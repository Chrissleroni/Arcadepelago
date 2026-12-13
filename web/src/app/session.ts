import type { CoreModule, HintRequest, IndexApi, LockedTarget, NetworkItem, PartyApi, PickResult, PlayerSummary, StoreApi } from "../core/types";
import { ApClient, type ClientOptions } from "../net/client";
import type { SocketFactory } from "../net/socket";

export type StuckReport =
  | { status: "no_zip" }
  | { status: "done" | "unavailable"; sphere?: number; total?: number; missing: string[] }
  | { status: "ok"; sphere: number; total: number; open: number; missing: string[];
      games: Array<{ name: string; game: string; checks: number }>;
      items: Array<{ item: string; receiver: string; finder: string; hinted: boolean; location?: string }> };

export const ITEMS_ALL = 0b111;
export const ITEMS_NONE = 0;
const PARTY_GAME = "PartyLock";

export class Session {
  readonly store: StoreApi;
  main!: ApClient;
  index?: IndexApi;
  party?: PartyApi;
  partyClient?: ApClient;
  onChange: () => void = () => {};
  /** Called with the slots that just unlocked (the page plays a sound). */
  onUnlock: (slots: number[]) => void = () => {};
  /** The last thing the server refused on the PartyLock connection, for the dock to show. */
  partyNotice = "";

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
    this.subscribeHints();
    this.onChange();
    this.openPool();
  }

  /**
   * Every other slot gets one quiet connection, opened together right after login and kept for the whole visit.
   * The server prints a join and a leave line for each connection, so opening and closing one per hint filled the
   * chat with them; now each slot joins once here and leaves once when this page disconnects.
   */
  private pool = new Map<number, Promise<ApClient>>();

  private openSlot(slot: number): Promise<ApClient> {
    const name = this.players.find((p) => p.slot === slot)?.name;
    if (!name) return Promise.reject(new Error(`Unknown slot ${slot}`));
    const c = new ApClient(this.core, this.store, this.factory, this.url, this.options(name, ["HintGame"], ITEMS_NONE, false, { timeoutMs: 8000 }));
    const p = c.connect().then(() => c);
    this.pool.set(slot, p);
    p.catch(() => { if (this.pool.get(slot) === p) this.pool.delete(slot); }); // a failed slot is retried on its next use
    return p;
  }

  private openPool(): void {
    for (const p of this.players) {
      if (p.slot !== this.mySlot && !this.pool.has(p.slot)) this.openSlot(p.slot).catch(() => undefined);
    }
  }

  /** The server only pushes hint updates to clients that ask: read once, then watch for changes. */
  private subscribeHints(): void {
    const { team, slot } = this.main.room.summary();
    const key = this.core.hintsKey(team, slot);
    this.main.send(this.core.getPacket([key]));
    this.main.send(this.core.setNotifyPacket([key]));
  }

  refreshHints(): void {
    const { team, slot } = this.main.room.summary();
    this.main.send(this.core.getPacket([this.core.hintsKey(team, slot)]));
  }

  /** Hints created through this page since it connected (the server list only shows hints that involve your slot). */
  hintsWon = 0;

  /**
   * Optional: also connects the PartyLock slot (items on, so unlocks arrive) for the side dock.
   * It connects as a normal client of its own game, not as a Tracker: the server refuses location checks from
   * Tracker and HintGame clients, and the dock's claim buttons are location checks.
   */
  async connectParty(slotName: string): Promise<void> {
    this.partyClient?.close();
    this.party = undefined;
    this.partyNotice = "";
    const early: number[] = []; // items that arrive before the party state exists
    const c = new ApClient(this.core, this.store, this.factory, this.url,
      this.options(slotName, [], ITEMS_ALL, true, {
        game: PARTY_GAME,
        onNotice: (text) => { this.partyNotice = text; this.onChange(); },
        onEvent: (e) => {
          if (e.kind === "received_items") {
            const ids = e.items.map((i) => i.item);
            if (this.party) {
              const opened = this.party.applyReceived(ids);
              if (opened.length) this.onUnlock(opened);
            } else early.push(...ids);
          }
          if (e.kind !== "room_info" && e.kind !== "data_package") this.onChange();
        },
      }));
    try { await c.connect(); }
    catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      throw new Error(msg.includes("InvalidGame") ? "That slot is not a PartyLock slot." : msg);
    }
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

  /**
   * "I feel stuck": compares what every slot has checked with the seed's logic spheres and says where progress is waiting.
   * Spoiler on purpose, so the page asks first; it needs the seed zip.
   */
  async stuck(): Promise<StuckReport> {
    if (!this.index) return { status: "no_zip" };
    const checked: Array<[number, number[]]> = [];
    const hinted: Array<[number, number[]]> = [];
    const missing: string[] = [];
    await Promise.all(this.players.map(async (p) => {
      try {
        const r = await this.probe(p.slot);
        checked.push([p.slot, r.checked]);
        hinted.push([p.slot, r.hinted]);
      } catch { missing.push(this.playerName(p.slot)); }
    }));
    const a = this.index.stuckAdvice(checked, hinted);
    if (a.status !== "ok") return { status: a.status, sphere: a.sphere, total: a.total_spheres, missing };
    const gameOf = (slot: number) => this.players.find((p) => p.slot === slot)?.game ?? "";
    return {
      status: "ok", sphere: a.sphere, total: a.total_spheres, open: a.open_checks, missing,
      games: a.games.map((g) => ({ name: this.playerName(g.slot), game: gameOf(g.slot), checks: g.checks })),
      items: a.items.map((i) => ({
        item: this.store.itemName(gameOf(i.receiver), i.item_id) ?? `Item #${i.item_id}`,
        receiver: this.playerName(i.receiver), finder: this.playerName(i.finder), hinted: i.hinted,
        location: i.location_id === null ? undefined : (this.store.locationName(gameOf(i.finder), i.location_id) ?? `Location #${i.location_id}`),
      })),
    };
  }

  /** The pooled connection for a slot (reconnecting if it dropped or never opened); the main connection for your own. */
  private async slotClient(slot: number): Promise<ApClient> {
    if (slot === this.mySlot) return this.main;
    const pending = this.pool.get(slot);
    if (pending) {
      try {
        const c = await pending;
        if (c.open) return c;
      } catch { /* fall through and try again */ }
      if (this.pool.get(slot) === pending) this.pool.delete(slot);
    }
    return this.openSlot(slot);
  }

  private async probe(slot: number): Promise<{ checked: number[]; missing: number[]; hinted: number[] }> {
    const c = await this.slotClient(slot);
    const team = this.main.room.summary().team;
    c.send(this.core.getPacket([this.core.hintsKey(team, slot)]));
    await c.waitFor((e) => e.kind === "hints_changed", 2500).catch(() => undefined);
    return { checked: c.room.checkedIds(), missing: c.room.missingIds(), hinted: c.room.hintedLocations(slot) };
  }

  /** Picks and locks one target. Nothing about the item is shown by the caller until the win. */
  async pick(req: HintRequest): Promise<PickResult> {
    const r = await this.pickMany(req, 1);
    return r.targets[0] ? { kind: "locked", target: r.targets[0] } : { kind: "no_candidates", reason: r.reason ?? "Nothing left to hint." };
  }

  /**
   * Picks up to `n` different targets for the same request (the expert "three random hints" round). The room is probed
   * once; after each pick the chosen location counts as hinted so the next pick cannot repeat it.
   */
  async pickMany(req: HintRequest, n: number): Promise<{ targets: LockedTarget[]; reason?: string }> {
    const me = this.mySlot;
    const picker = new this.core.Picker(me);
    for (const p of this.players) picker.setName(p.slot, p.alias);
    const plan = this.index ? picker.planWithIndex(req, this.index) : picker.plan(req);
    const room = this.main.room;
    const status = new Map<number, { checked: number[]; missing: number[]; hinted: number[] }>();
    const set = (slot: number, checked: number[], missing: number[], hinted: number[]) => {
      status.set(slot, { checked, missing, hinted });
      picker.setSlotStatus(slot, checked, missing, hinted);
    };
    if (plan.use_connected) set(me, room.checkedIds(), room.missingIds(), room.hintedLocations(me));
    for (const slot of plan.probe_slots) {
      try { const s = await this.probe(slot); set(slot, s.checked, s.missing, s.hinted); }
      catch { picker.markUnverified(slot); }
    }
    if (plan.needs_scout) {
      const sp = picker.scoutPlan(req);
      if (sp) {
        const c = await this.slotClient(sp.slot);
        picker.setScoutResults(await c.scout(sp.location_ids, 0));
      }
    }
    const targets: LockedTarget[] = [];
    let reason: string | undefined;
    for (let i = 0; i < n; i++) {
      const seed = Math.floor(Math.random() * 2 ** 52);
      const r = this.index ? picker.pickWithIndex(req, this.index, seed) : picker.pick(req, seed);
      if (r.kind !== "locked") { reason = r.reason; break; }
      targets.push(r.target);
      const st = status.get(r.target.finding_slot);
      if (st) { st.hinted = [...st.hinted, r.target.location_id]; picker.setSlotStatus(r.target.finding_slot, st.checked, st.missing, st.hinted); }
    }
    return targets.length ? { targets } : { targets, reason: reason ?? "Nothing left to hint." };
  }

  /** After the win: create a real hint through a connection as the slot that owns the location. */
  async createHint(t: LockedTarget): Promise<{ synced: boolean; item?: NetworkItem; reason?: string }> {
    try {
      const c = await this.slotClient(t.finding_slot);
      const [item] = await c.scout([t.location_id], 2);
      if (!item) return { synced: false, reason: "The server returned nothing for that location." };
      this.hintsWon++;
      this.refreshHints();
      this.onChange();
      return { synced: true, item };
    } catch (e) {
      return { synced: false, reason: e instanceof Error ? e.message : String(e) };
    }
  }

  close(): void {
    this.main?.close();
    this.partyClient?.close();
    for (const p of this.pool.values()) p.then((c) => c.close(), () => undefined);
    this.pool.clear();
  }
}
