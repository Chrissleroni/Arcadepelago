import type { CoreEvent, CoreModule, NetworkItem, RoomApi, StoreApi } from "../core/types";
import type { Socket, SocketFactory } from "./socket";

export interface ClientOptions {
  name: string;
  password?: string;
  tags: string[];
  itemsHandling: number;
  slotData?: boolean;
  /** The slot's game. Needed by a normal (untagged) client; HintGame and Tracker may leave it empty. */
  game?: string;
  /** Called with the text of any InvalidPacket the server sends back (for example a refused location check). */
  onNotice?: (text: string) => void;
  timeoutMs?: number;
  /** Persists data packages between visits. */
  cache?: { get(key: string): string | null; set(key: string, value: string): void };
  onEvent?: (e: CoreEvent) => void;
}

const UUID = () => (globalThis.crypto?.randomUUID?.() ?? `hint-arcade-${Math.random().toString(36).slice(2)}`);

/** One Archipelago connection. All parsing and state live in the Rust core (`room`); this only moves strings. */
export class ApClient {
  readonly room: RoomApi;
  private sock: Socket | null = null;
  private waiters: Array<(e: CoreEvent) => boolean> = [];
  private closed = false;

  constructor(private core: CoreModule, private store: StoreApi, private factory: SocketFactory,
              private url: string, private opts: ClientOptions) {
    this.room = new core.Room();
  }

  connect(): Promise<void> {
    return new Promise<void>((resolve, reject) => {
      const timeout = setTimeout(() => fail("Timed out connecting."), this.opts.timeoutMs ?? 15000);
      const fail = (msg: string) => { clearTimeout(timeout); this.close(); reject(new Error(msg)); };
      const sock = this.factory(this.url);
      this.sock = sock;
      sock.onerror = (m) => fail(`Could not reach the server (${m}).`);
      sock.onclose = (r) => { this.closed = true; fail(`Disconnected: ${r}`); };
      sock.onmessage = (raw) => {
        if (raw.includes("InvalidPacket")) this.reportNotices(raw);
        let events: CoreEvent[];
        try { events = this.room.apply(raw); } catch (e) { return fail(String(e)); }
        for (const ev of events) {
          this.opts.onEvent?.(ev);
          this.waiters = this.waiters.filter((w) => !w(ev));
          if (ev.kind === "room_info") this.onRoomInfo(ev);
          else if (ev.kind === "data_package") this.onDataPackage(ev);
          else if (ev.kind === "refused") fail(`Refused: ${ev.errors.join(", ") || "unknown reason"}`);
          else if (ev.kind === "connected") { clearTimeout(timeout); sock.onclose = (r) => { this.closed = true; this.opts.onEvent?.({ kind: "players_changed" }); void r; }; resolve(); }
        }
      };
    });
  }

  private connectNow(): void {
    const o = this.opts;
    let packet = this.core.connectPacket(o.name, o.password || undefined, UUID(), 0, 6, o.tags, o.itemsHandling, o.slotData ?? false);
    if (o.game) { // the core leaves "game" empty, which only HintGame and Tracker clients may do
      const list = JSON.parse(packet) as Array<Record<string, unknown>>;
      for (const p of list) if (p.cmd === "Connect") p.game = o.game;
      packet = JSON.stringify(list);
    }
    this.send(packet);
  }

  private reportNotices(raw: string): void {
    try {
      for (const p of JSON.parse(raw) as Array<{ cmd?: string; text?: string; original_cmd?: string }>) {
        if (p.cmd === "InvalidPacket") this.opts.onNotice?.(`${p.original_cmd ?? "A request"} was refused by the server: ${p.text ?? "no reason given"}`);
      }
    } catch { /* not JSON we understand: the core will deal with it */ }
  }

  private onRoomInfo(ev: Extract<CoreEvent, { kind: "room_info" }>): void {
    let missing = this.store.missingGames(ev.games, ev.checksums);
    const cache = this.opts.cache;
    if (cache) {
      for (const g of missing) {
        const hit = cache.get(`dp:${g}:${ev.checksums[g]}`);
        if (hit) { try { this.store.addGame(g, ev.checksums[g]!, hit); } catch { /* refetch */ } }
      }
      missing = this.store.missingGames(ev.games, ev.checksums);
    }
    if (missing.length) this.send(this.core.getDataPackagePacket(missing));
    else this.connectNow();
  }

  private onDataPackage(ev: Extract<CoreEvent, { kind: "data_package" }>): void {
    for (const g of ev.games) {
      this.store.addGame(g.game, g.checksum, g.json);
      try { this.opts.cache?.set(`dp:${g.game}:${g.checksum}`, g.json); } catch { /* quota */ }
    }
    this.connectNow();
  }

  /** False once the socket has closed (a pooled connection that dropped must not be reused). */
  get open(): boolean { return !this.closed; }

  send(raw: string): void { if (!this.closed) this.sock?.send(raw); }

  /** Resolves with the first event matching `pred`, or rejects on timeout. */
  waitFor(pred: (e: CoreEvent) => boolean, ms = 10000): Promise<CoreEvent> {
    return new Promise((resolve, reject) => {
      const t = setTimeout(() => { this.waiters = this.waiters.filter((w) => w !== w0); reject(new Error("Timed out waiting for the server.")); }, ms);
      const w0 = (e: CoreEvent) => { if (pred(e)) { clearTimeout(t); resolve(e); return true; } return false; };
      this.waiters.push(w0);
    });
  }

  /** LocationScouts in batches. createAsHint: 0 silent, 2 persistent hint. */
  async scout(ids: number[], createAsHint: 0 | 2): Promise<NetworkItem[]> {
    const out: NetworkItem[] = [];
    const size = 500;
    for (let i = 0; i < ids.length; i += size) {
      const batch = ids.slice(i, i + size);
      const p = this.waitFor((e) => e.kind === "location_info");
      this.send(this.core.scoutsPacket(batch, createAsHint));
      const ev = await p;
      if (ev.kind === "location_info") out.push(...ev.items);
    }
    return out;
  }

  close(): void { this.closed = true; try { this.sock?.close(); } catch { /* already closed */ } }
}
