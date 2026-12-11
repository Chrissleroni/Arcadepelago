export interface ParsedAddress { url: string; secure: boolean; mixedContent: boolean }

/** Accepts "archipelago.gg:38281", "wss://host:port", "ws://host:port", "http(s)://..." and returns a websocket URL. */
export function parseAddress(input: string, pageIsHttps: boolean): ParsedAddress | null {
  let s = input.trim();
  if (!s) return null;
  s = s.replace(/^https:\/\//i, "wss://").replace(/^http:\/\//i, "ws://");
  let secure: boolean;
  if (/^wss:\/\//i.test(s)) secure = true;
  else if (/^ws:\/\//i.test(s)) secure = false;
  else {
    // Bare host: the public server and any TLS-fronted host want wss, a bare IP or localhost wants ws.
    const host = s.split(":")[0]!.toLowerCase();
    secure = !(/^\d{1,3}(\.\d{1,3}){3}$/.test(host) || host === "localhost" || host.endsWith(".local"));
    s = (secure ? "wss://" : "ws://") + s;
  }
  let u: URL;
  try { u = new URL(s); } catch { return null; }
  if (!u.hostname) return null;
  return { url: u.toString().replace(/\/$/, ""), secure, mixedContent: pageIsHttps && !secure };
}
