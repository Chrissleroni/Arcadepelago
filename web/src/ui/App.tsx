import { useEffect, useState } from "preact/hooks";
import { Session } from "../app/session";
import { resolveWin, type WinCard } from "../app/resolveWin";
import { store as prefs } from "../app/storage";
import { loadCore } from "../core/load";
import type { CoreModule, HintRequest, LockedTarget, SearchHit, Tier } from "../core/types";
import { parseAddress } from "../net/address";
import { browserSocket, type SocketFactory } from "../net/socket";
import { Minesweeper } from "./Minesweeper";
import { Dock } from "./Dock";

type Screen = "connect" | "home" | "play" | "result";
const TIER_NAME: Record<Tier, string> = { random: "Random hint", random_progression: "Random progression hint", selected: "Chosen hint" };
const TIER_LEVEL: Record<Tier, 0 | 1 | 2> = { random: 0, random_progression: 1, selected: 2 };

export interface AppProps { load?: () => Promise<CoreModule>; socket?: SocketFactory }

export function App({ load = loadCore, socket = browserSocket }: AppProps = {}) {
  const [core, setCore] = useState<CoreModule>();
  const [coreErr, setCoreErr] = useState("");
  const [s, setS] = useState<Session>();
  const [, setTick] = useState(0);
  const [screen, setScreen] = useState<Screen>("connect");
  const [target, setTarget] = useState<{ t: LockedTarget; tier: Tier }>();
  const [card, setCard] = useState<WinCard & { synced: boolean; reason?: string }>();
  const [round, setRound] = useState(0);

  useEffect(() => { load().then(setCore, (e) => setCoreErr(String(e))); }, []);

  return (
    <div class="shell">
      <div class="page">
      <header class="masthead">
        <svg class="mark" viewBox="0 0 40 40" aria-hidden="true"><circle cx="20" cy="20" r="17" fill="none" stroke="currentColor" stroke-width="2"/><path d="M20 5l4 15-4 15-4-15z" fill="var(--coral)"/><path d="M5 20l15-4 15 4-15 4z" fill="none" stroke="currentColor" stroke-width="1.5"/></svg>
        <div>
          <div class="wordmark">Hint Arcade</div>
          <div class="tagline">win a game, chart a hint</div>
        </div>
        {s && screen !== "connect" && <button class="secondary push" onClick={() => { s.close(); setS(undefined); setScreen("connect"); }}>Disconnect</button>}
      </header>
      <main>
      {s && screen !== "connect" && (
        <p class="logline" role="status">
          <span>Logged in as <strong>{s.playerName(s.mySlot)}</strong></span>
          <span>{s.main.room.summary().missing_count} locations left · {s.main.room.summary().hint_count} hints</span>
        </p>
      )}
      {coreErr && <div class="card err">Could not load the game engine: {coreErr}</div>}
      {!core && !coreErr && <div class="card mut">Loading…</div>}
      {core && screen === "connect" && <Connect core={core} socket={socket} onReady={(sess) => {
        sess.onChange = () => setTick((n) => n + 1);
        setS(sess); setScreen("home");
      }} />}
      {core && s && screen === "home" && <Home s={s} onPicked={(t, tier) => { setTarget({ t, tier }); setRound((r) => r + 1); setScreen("play"); }} />}
      {core && s && target && screen === "play" && (
        <div class="card">
          <h2>{TIER_NAME[target.tier]}</h2>
          <p class="mut">Win to reveal what is at one location in {s.playerName(target.t.finding_slot)}'s world. The target is already locked, so a loss only costs a new board.</p>
          <Minesweeper key={round} core={core} tier={TIER_LEVEL[target.tier]}
            onWin={async () => {
              const r = await s.createHint(target.t);
              const c = resolveWin(s.store, s.players, target.t, r.item);
              setCard({ ...c, synced: r.synced, reason: r.reason }); setScreen("result");
            }}
            onLose={() => { /* keep the screen; offer retry below */ }} />
          <div class="row"><button class="secondary" onClick={() => setRound((r) => r + 1)}>New board</button>
            <button class="secondary" onClick={() => setScreen("home")}>Give up</button></div>
        </div>
      )}
      {screen === "result" && card && (
        <div class="card win">
          <h1>You won!</h1>
          <p class="hint-text"><span class={card.kind}>{card.itemName}</span> for <strong>{card.receiverName}</strong> is at <strong>{card.locationName}</strong> in <strong>{card.finderName}</strong>'s world. <span class={`pill ${card.kind}`}>{card.kind}</span></p>
          {card.synced ? <p class="ok">Hint saved on the server.</p>
            : <p class="err">The server hint could not be created ({card.reason}). Share it by hand below.</p>}
          <div class="row" style={{ justifyContent: "center" }}>
            <button onClick={() => navigator.clipboard?.writeText(card.discord)}>Copy for Discord</button>
            <button class="secondary" onClick={() => setScreen("home")}>Back to the arcade</button>
          </div>
        </div>
      )}
      </main>
      </div>
      {core && s && screen !== "connect" && <Dock s={s} />}
    </div>
  );
}

function Connect({ core, socket, onReady }: { core: CoreModule; socket: SocketFactory; onReady: (s: Session) => void }) {
  const [addr, setAddr] = useState(prefs.get("addr") ?? "archipelago.gg:");
  const [name, setName] = useState(prefs.get("slot") ?? "");
  const [pw, setPw] = useState("");
  const [zip, setZip] = useState<File>();
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const parsed = parseAddress(addr, location.protocol === "https:");

  async function go() {
    if (!parsed) return setErr("That address does not look right.");
    setBusy(true); setErr("");
    try {
      prefs.set("addr", addr); prefs.set("slot", name);
      const sess = new Session(core, socket, parsed.url, pw || undefined, prefs);
      await sess.connect(name);
      if (zip) sess.loadZip(new Uint8Array(await zip.arrayBuffer()));
      onReady(sess);
    } catch (e) { setErr(e instanceof Error ? e.message : String(e)); } finally { setBusy(false); }
  }
  return (
    <div class="card">
      <h2>Connect to your room</h2>
      <label for="f-addr">Server address</label><input id="f-addr" type="text" value={addr} onInput={(e) => setAddr(e.currentTarget.value)} />
      {parsed?.mixedContent && <p class="err">This page is https, so browsers block plain ws:// servers. Use a wss:// address (archipelago.gg works) or open this page from http://localhost.</p>}
      <label for="f-slot">Your slot name</label><input id="f-slot" type="text" value={name} onInput={(e) => setName(e.currentTarget.value)} />
      <label for="f-pw">Room password (if any)</label><input id="f-pw" type="password" value={pw} onInput={(e) => setPw(e.currentTarget.value)} />
      <label for="f-zip">Seed zip (optional; unlocks exact "choose an item" hints)</label>
      <input id="f-zip" type="file" accept=".zip" onChange={(e) => setZip(e.currentTarget.files?.[0])} />
      {err && <p class="err">{err}</p>}
      <div class="row"><button disabled={busy || !name || !parsed} onClick={go}>{busy ? "Connecting…" : "Connect"}</button></div>
      <p class="mut">Honor system: the arcade can hand out hints, it cannot stop anyone from peeking at the spoiler.</p>
    </div>
  );
}

function Home({ s, onPicked }: { s: Session; onPicked: (t: LockedTarget, tier: Tier) => void }) {
  const others = s.players;
  const [slot, setSlot] = useState(s.mySlot);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState("");
  const zipMode = !!s.index;
  const game = others.find((p) => p.slot === slot)?.game ?? "";

  useEffect(() => {
    if (query.trim().length < 2) return setHits([]);
    setHits(zipMode
      ? s.store.searchItems(game, query, s.index!.itemIdsFor(slot), 12)
      : s.store.searchLocations(game, query, s.main.room.missingIds().length && slot === s.mySlot ? s.main.room.missingIds() : null, 12));
  }, [query, slot]);

  async function run(req: HintRequest, tier: Tier) {
    setBusy(true); setMsg("");
    try {
      const r = await s.pick(req);
      if (r.kind === "locked") onPicked(r.target, tier); else setMsg(r.reason);
    } catch (e) { setMsg(e instanceof Error ? e.message : String(e)); } finally { setBusy(false); }
  }
  return (
    <div>
      <div class="card">
        <label for="f-for">Hint for</label>
        <select id="f-for" value={slot} onChange={(e) => { setSlot(Number(e.currentTarget.value)); setHits([]); }}>
          {others.map((p) => <option key={p.slot} value={p.slot}>{p.alias} ({p.game})</option>)}
        </select>
        <div class="tiers">
          <button class="tier" disabled={busy} onClick={() => run({ kind: "random", slot }, "random")}>Random hint<small>9×9 minesweeper</small></button>
          <button class="tier" disabled={busy} onClick={() => run({ kind: "random_progression", slot }, "random_progression")}>Random progression<small>16×16 minesweeper</small></button>
        </div>
      </div>
      <div class="card">
        <h2>{zipMode ? "Choose an item" : "Choose a location"} (expert)</h2>
        <input type="text" placeholder={zipMode ? "Search items this player still needs" : "Search locations"} value={query} onInput={(e) => setQuery(e.currentTarget.value)} />
        {hits.map((h) => (
          <div class="row" key={h.id} style={{ marginTop: 6 }}>
            <span class="grow">{h.name}</span>
            <button disabled={busy} onClick={() => run(zipMode ? { kind: "selected_item", receiving_slot: slot, item_id: h.id } : { kind: "selected_location", slot, location_id: h.id }, "selected")}>Play</button>
          </div>
        ))}
        {!zipMode && <p class="mut">No spoiler zip loaded: you pick a location. Load the seed zip on the connect screen to pick an item instead.</p>}
      </div>
      {msg && <p class="err">{msg}</p>}
    </div>
  );
}
