import { afterEach, describe, expect, it } from "vitest";
import { makeFakeCore } from "../test/fakeCore";
import { type FakeServer, nodeSocket, startServer } from "../test/fakeServer";
import { ApClient } from "./client";
import { Session } from "../app/session";

let server: FakeServer | undefined;
afterEach(async () => { await server?.close(); server = undefined; });
const opts = { name: "Alex", tags: ["HintGame"], itemsHandling: 0 };

describe("ApClient", () => {
  it("runs RoomInfo -> GetDataPackage -> Connect and resolves", async () => {
    server = await startServer();
    const log: string[] = [];
    const core = makeFakeCore(log);
    const c = new ApClient(core, new core.Store(), nodeSocket, server.url, opts);
    await c.connect();
    expect(server.received.map((p) => p.cmd)).toEqual(["GetDataPackage", "Connect"]);
    expect(log).toEqual(["addGame:G"]);
    c.close();
  });
  it("skips GetDataPackage when the cache has the game", async () => {
    server = await startServer();
    const core = makeFakeCore();
    const mem = new Map([["dp:G:c1", "{}"]]);
    const c = new ApClient(core, new core.Store(), nodeSocket, server.url, { ...opts, cache: { get: (k) => mem.get(k) ?? null, set: (k, v) => void mem.set(k, v) } });
    await c.connect();
    expect(server.received.map((p) => p.cmd)).toEqual(["Connect"]);
    c.close();
  });
  it("rejects with the server's refusal", async () => {
    server = await startServer({ refuse: true });
    const core = makeFakeCore();
    const c = new ApClient(core, new core.Store(), nodeSocket, server.url, opts);
    await expect(c.connect()).rejects.toThrow(/InvalidSlot/);
  });
  it("rejects when nothing listens", async () => {
    const core = makeFakeCore();
    const c = new ApClient(core, new core.Store(), nodeSocket, "ws://127.0.0.1:1", { ...opts, timeoutMs: 2000 });
    await expect(c.connect()).rejects.toThrow();
  });
  it("scouts and returns LocationInfo items; sends create_as_hint", async () => {
    server = await startServer({ items: [{ item: 5, location: 77, player: 2, flags: 1 }] });
    const core = makeFakeCore();
    const c = new ApClient(core, new core.Store(), nodeSocket, server.url, opts);
    await c.connect();
    const items = await c.scout([77], 2);
    expect(items).toEqual([{ item: 5, location: 77, player: 2, flags: 1 }]);
    expect(server.received.at(-1)).toMatchObject({ cmd: "LocationScouts", create_as_hint: 2 });
    c.close();
  });
});

describe("Session", () => {
  it("creates the hint through a connection as the finding slot's owner", async () => {
    server = await startServer({ items: [{ item: 5, location: 77, player: 2, flags: 1 }] });
    const core = makeFakeCore();
    const s = new Session(core, nodeSocket, server.url, undefined, undefined);
    await s.connect("Alex");
    const r = await s.createHint({ tier: "random", finding_slot: 2, location_id: 77, receiving_slot: null, item_id: null, item_flags: null });
    expect(r.synced).toBe(true);
    expect(server.connections()).toBe(2); // main + a temporary connection as Sam
    s.close();
  });
  it("reports a local-only outcome instead of throwing when the hint connection fails", async () => {
    server = await startServer({ items: [] });
    const core = makeFakeCore();
    const s = new Session(core, nodeSocket, server.url, undefined, undefined);
    await s.connect("Alex");
    const r = await s.createHint({ tier: "random", finding_slot: 1, location_id: 99, receiving_slot: null, item_id: null, item_flags: null });
    expect(r.synced).toBe(false);
    s.close();
  });
  it("probes other slots and locks a target", async () => {
    server = await startServer();
    const core = makeFakeCore();
    const s = new Session(core, nodeSocket, server.url, undefined, undefined);
    await s.connect("Alex");
    const r = await s.pick({ kind: "random", slot: 2 });
    expect(r.kind).toBe("locked");
    expect(server.connections()).toBe(2); // probe of slot 2
    s.close();
  });
});
