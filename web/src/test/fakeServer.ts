import { WebSocketServer, WebSocket } from "ws";
import type { Socket, SocketFactory } from "../net/socket";

export interface FakeServer { url: string; received: Array<Record<string, unknown>>; close(): Promise<void>; connections: () => number }

/** Behaves like an Archipelago room: RoomInfo on open, answers Connect / GetDataPackage / LocationScouts. */
export async function startServer(opts: { refuse?: boolean; items?: Array<{ item: number; location: number; player: number; flags: number }> } = {}): Promise<FakeServer> {
  const wss = new WebSocketServer({ port: 0 });
  const received: Array<Record<string, unknown>> = [];
  let conns = 0;
  wss.on("connection", (ws: WebSocket) => {
    conns++;
    ws.send(JSON.stringify([{ cmd: "RoomInfo" }]));
    ws.on("message", (raw) => {
      for (const p of JSON.parse(String(raw)) as Array<Record<string, unknown>>) {
        received.push(p);
        if (p.cmd === "GetDataPackage") ws.send(JSON.stringify([{ cmd: "DataPackage" }]));
        if (p.cmd === "Connect") ws.send(JSON.stringify([opts.refuse ? { cmd: "ConnectionRefused", errors: ["InvalidSlot"] } : { cmd: "Connected" }]));
        if (p.cmd === "LocationScouts") ws.send(JSON.stringify([{ cmd: "LocationInfo", locations: (opts.items ?? []).filter((i) => (p.locations as number[]).includes(i.location)) }]));
        if (p.cmd === "Get") ws.send(JSON.stringify([{ cmd: "Retrieved" }]));
      }
    });
  });
  await new Promise<void>((r) => wss.on("listening", () => r()));
  const port = (wss.address() as { port: number }).port;
  return { url: `ws://127.0.0.1:${port}`, received, connections: () => conns,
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
