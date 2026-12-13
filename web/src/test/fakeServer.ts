import { WebSocketServer, WebSocket } from "ws";
import type { Socket, SocketFactory } from "../net/socket";

export interface FakeServer {
  url: string; received: Array<Record<string, unknown>>; close(): Promise<void>; connections: () => number;
  /** Location checks the server accepted (a Tracker or HintGame client's are refused, like the real server does). */
  checks: number[][];
  /** Sends a message to every connected client, as the server does when something happens elsewhere. */
  push(packets: unknown[]): void;
}

/** The tags that make the real server refuse LocationChecks from a client. */
const NO_LOCATIONS = ["HintGame", "Tracker", "TextOnly"];

/** Behaves like an Archipelago room: RoomInfo on open, answers Connect / GetDataPackage / LocationScouts. */
export async function startServer(opts: { refuse?: boolean; items?: Array<{ item: number; location: number; player: number; flags: number }> } = {}): Promise<FakeServer> {
  const wss = new WebSocketServer({ port: 0 });
  const received: Array<Record<string, unknown>> = [];
  const checks: number[][] = [];
  let conns = 0;
  wss.on("connection", (ws: WebSocket) => {
    conns++;
    ws.send(JSON.stringify([{ cmd: "RoomInfo" }]));
    let noLocations = false;
    ws.on("message", (raw) => {
      for (const p of JSON.parse(String(raw)) as Array<Record<string, unknown>>) {
        received.push(p);
        if (p.cmd === "GetDataPackage") ws.send(JSON.stringify([{ cmd: "DataPackage" }]));
        if (p.cmd === "Connect") {
          const tags = (p.tags as string[] | undefined) ?? [];
          noLocations = tags.some((t) => NO_LOCATIONS.includes(t));
          // a normal client has to name its game; only HintGame and Tracker clients may leave it empty
          const badGame = !tags.some((t) => t === "HintGame" || t === "Tracker") && p.game !== "PartyLock";
          ws.send(JSON.stringify([opts.refuse ? { cmd: "ConnectionRefused", errors: ["InvalidSlot"] } : badGame ? { cmd: "ConnectionRefused", errors: ["InvalidGame"] } : { cmd: "Connected" }]));
        }
        if (p.cmd === "LocationChecks") {
          if (noLocations) ws.send(JSON.stringify([{ cmd: "InvalidPacket", type: "cmd", text: "Trackers can't register new Location Checks", original_cmd: "LocationChecks" }]));
          else { checks.push(p.locations as number[]); ws.send(JSON.stringify([{ cmd: "RoomUpdate", checked_locations: p.locations }])); }
        }
        if (p.cmd === "LocationScouts") ws.send(JSON.stringify([{ cmd: "LocationInfo", locations: (opts.items ?? []).filter((i) => (p.locations as number[]).includes(i.location)) }]));
        if (p.cmd === "Get") ws.send(JSON.stringify([{ cmd: "Retrieved" }]));
      }
    });
  });
  await new Promise<void>((r) => wss.on("listening", () => r()));
  const port = (wss.address() as { port: number }).port;
  return { url: `ws://127.0.0.1:${port}`, received, checks, connections: () => conns,
    push: (packets) => { for (const c of wss.clients) c.send(JSON.stringify(packets)); },
    close: () => new Promise((r) => { for (const c of wss.clients) c.terminate(); wss.close(() => r()); }) };
}

export const nodeSocket: SocketFactory = (url) => {
  const ws = new WebSocket(url);
  const s: Socket = { send: (d) => ws.send(d), close: () => ws.close(), onopen: null, onmessage: null, onclose: null, onerror: null };
  ws.on("open", () => s.onopen?.());
  ws.on("message", (d) => s.onmessage?.(String(d)));
  ws.on("close", (_c, r) => s.onclose?.(String(r) || "closed"));
  ws.on("error", (e) => s.onerror?.(String(e.message)));
  return s;
};
