export interface Socket {
  send(data: string): void;
  close(): void;
  onopen: (() => void) | null;
  onmessage: ((data: string) => void) | null;
  onclose: ((reason: string) => void) | null;
  onerror: ((msg: string) => void) | null;
}
export type SocketFactory = (url: string) => Socket;

export const browserSocket: SocketFactory = (url) => {
  const ws = new WebSocket(url);
  const s: Socket = {
    send: (d) => ws.send(d), close: () => ws.close(),
    onopen: null, onmessage: null, onclose: null, onerror: null,
  };
  ws.onopen = () => s.onopen?.();
  ws.onmessage = (e) => s.onmessage?.(typeof e.data === "string" ? e.data : "");
  ws.onclose = (e) => s.onclose?.(e.reason || `closed (${e.code})`);
  ws.onerror = () => s.onerror?.("connection error");
  return s;
};
