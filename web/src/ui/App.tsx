import { useEffect, useState } from "preact/hooks";
import { Session, type StuckReport } from "../app/session";
import { resolveWin, type WinCard } from "../app/resolveWin";
import { store as prefs } from "../app/storage";
import { isMuted, setMuted, sfx } from "../app/sound";
import { loadCore } from "../core/load";
import type { CoreModule, HintRequest, LockedTarget, SearchHit } from "../core/types";
import { parseAddress } from "../net/address";
import { browserSocket, type SocketFactory } from "../net/socket";
import { DebugPanel } from "./DebugPanel";
import { Dock } from "./Dock";
import { GAMES, type GameDef, type Level, gameById } from "./games/registry";

type Screen = "connect" | "home" | "play" | "result";
type Mode = "random" | "random_progression" | "selected" | "triple";
const MODE_NAME: Record<Mode, string> = { random: "Random hint", random_progression: "Random progression hint", selected: "Chosen hint", triple: "Expert: three random hints" };
const MODE_LEVEL: Record<Mode, Level> = { random: 0, random_progression: 1, selected: 2, triple: 3 };

interface Round { mode: Mode; targets: LockedTarget[]; game: GameDef }
type Result = WinCard & { synced: boolean; reason?: string };

export interface AppProps { load?: () => Promise<CoreModule>; socket?: SocketFactory }

export function App({ load = loadCore, socket = browserSocket }: AppProps = {}) {
  const [core, setCore] = useState<CoreModule>();
  const [coreErr, setCoreErr] = useState("");
  const [s, setS] = useState<Session>();
  const [, setTick] = useState(0);
  const [screen, setScreen] = useState<Screen>("connect");
  const [round, setRound] = useState<Round>();
  const [cards, setCards] = useState<Result[]>([]);
  const [board, setBoard] = useState(0);
  const [claiming, setClaiming] = useState(false);
  const [muted, setMutedState] = useState(isMuted());

  useEffect(() => { load().then(setCore, (e) => setCoreErr(String(e))); }, []);

  async function won() {
    if (!s || !round || claiming) return;
    sfx("win");
    setClaiming(true);
    const out: Result[] = [];
    for (const t of round.targets) {
      const r = await s.createHint(t);
      out.push({ ...resolveWin(s.store, s.players, t, r.item), synced: r.synced, reason: r.reason });
    }
    setCards(out); setClaiming(false); setScreen("result");
  }

  const sum = s && screen !== "connect" ? s.main.room.summary() : undefined;
  const View = round?.game.View;
  return (
    <div class="shell">
      <div class="page">
      <header class="masthead">
        <svg class="mark" viewBox="0 0 40 40" aria-hidden="true"><circle cx="20" cy="20" r="17" fill="none" stroke="currentColor" stroke-width="2"/><path d="M20 5l4 15-4 15-4-15z" fill="var(--coral)"/><path d="M5 20l15-4 15 4-15 4z" fill="none" stroke="currentColor" stroke-width="1.5"/></svg>
        <div>
          <div class="wordmark">Hint Arcade</div>
          <div class="tagline">win a game, chart a hint</div>
        </div>
        <button class={`secondary icon ${s && screen !== "connect" ? "" : "push"}`} aria-label={muted ? "Turn sounds on" : "Mute sounds"} aria-pressed={muted}
                onClick={() => { const m = !muted; setMuted(m); setMutedState(m); if (!m) sfx("click"); }}>{muted ? "🔇" : "🔊"}</button>
        {s && screen !== "connect" && <button class="secondary push" onClick={() => { s.close(); setS(undefined); setScreen("connect"); }}>Disconnect</button>}
      </header>
      <main class={screen === "play" ? "playing" : ""}>
      {s && sum && (
        <p class="logline" role="status">
          <span>Logged in as <strong>{s.playerName(s.mySlot)}</strong></span>
          <span>Your locations left: {sum.missing_count} · Hints won here: {s.hintsWon} · Hints on the server for you: {sum.hint_count}</span>
        </p>
      )}
      {coreErr && <div class="card err">Could not load the game engine: {coreErr}</div>}
      {!core && !coreErr && <div class="card mut">Loading…</div>}
      {core && screen === "connect" && <Connect core={core} socket={socket} onReady={(sess) => {
        sess.onChange = () => setTick((n) => n + 1);
        sess.onUnlock = () => sfx("unlock");
        setS(sess); setScreen("home");
      }} />}
      {core && s && screen === "home" && <Home s={s} onPicked={(targets, mode, game) => { setRound({ mode, targets, game }); setBoard((r) => r + 1); setScreen("play"); }} />}
      {core && s && round && View && screen === "play" && (
        <div class="card">
          <h2>{MODE_NAME[round.mode]} · {round.game.name}</h2>
          <p class="mut">
            {round.targets.length > 1 ? `Win to reveal ${round.targets.length} hints` : `Win to reveal what is at one location in ${s.playerName(round.targets[0]!.finding_slot)}'s world`}.
            {" "}The targets are already locked, so a loss only costs a new board.
          </p>
          <View key={board} core={core} level={MODE_LEVEL[round.mode]} onWin={won} onLose={() => sfx("lose")} />
          {claiming && <p class="mut">Claiming your hint…</p>}
          <div class="row"><button class="secondary" onClick={() => setBoard((r) => r + 1)}>New board</button>
            <button class="secondary" onClick={() => setScreen("home")}>Give up</button></div>
        </div>
      )}
      {screen === "result" && cards.length > 0 && (
        <div class="card win">
          <h1>You won!</h1>
          {cards.map((card, i) => (
            <div key={i} style={{ marginBottom: ".9rem" }}>
              <p class="hint-text"><span class={card.kind}>{card.itemName}</span> for <strong>{card.receiverName}</strong> is at <strong>{card.locationName}</strong> in <strong>{card.finderName}</strong>'s world. <span class={`pill ${card.kind}`}>{card.kind}</span></p>
              {card.synced ? <p class="ok">Hint saved on the server.</p>
                : <p class="err">The server hint could not be created ({card.reason}). Share it by hand below.</p>}
            </div>
          ))}
          <div class="row" style={{ justifyContent: "center" }}>
            <button onClick={() => navigator.clipboard?.writeText(cards.map((c) => c.discord).join("\n"))}>Copy for Discord</button>
            <button class="secondary" onClick={() => setScreen("home")}>Back to the arcade</button>
          </div>
        </div>
      )}
      <DebugPanel />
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

/** The "I feel stuck" card: asks first because the answer is a spoiler, then shows where progress is waiting. */
function Stuck({ s }: { s: Session }) {
  const [step, setStep] = useState<"idle" | "sure" | "busy" | "shown">("idle");
  const [report, setReport] = useState<StuckReport>();
  async function go() {
    setStep("busy");
    try { setReport(await s.stuck()); } catch { setReport({ status: "unavailable", missing: [] }); }
    setStep("shown");
  }
  return (
    <div class="card stuck">
      <h2>Feeling stuck?</h2>
      {step === "idle" && (<>
        <p class="mut">Compares everyone's progress with the seed and points at what to hint for or which games to play. It spoils some of the seed.</p>
        <button class="secondary" onClick={() => setStep("sure")}>I feel stuck</button>
      </>)}
      {step === "sure" && (<>
        <p>Are you sure? This reveals which items are holding the run up, and you cannot un-see it.</p>
        <div class="row">
          <button onClick={go}>Yes, show me</button>
          <button class="secondary" onClick={() => setStep("idle")}>No, keep playing</button>
        </div>
      </>)}
      {step === "busy" && <p class="mut" role="status">Checking every slot…</p>}
      {step === "shown" && report && (
        <div role="status" aria-label="Stuck advice">
          {report.status === "no_zip" && <p>Load the seed zip on the connect screen first. Without it there is nothing to compare against.</p>}
          {report.status === "unavailable" && <p>This seed has no progression order to compare with.</p>}
          {report.status === "done" && <p>Nothing left that blocks the run: every required check is already found.</p>}
          {report.status === "ok" && (<>
            <p>You are in <strong>step {report.sphere} of {report.total}</strong>. {report.open} progression {report.open === 1 ? "check is" : "checks are"} reachable right now.</p>
            <p class="mut">Games to play:</p>
            <ul>{report.games.map((g) => <li key={g.name}><strong>{g.name}</strong> ({g.game}): {g.checks} {g.checks === 1 ? "check" : "checks"}</li>)}</ul>
            <p class="mut">Items to hint for:</p>
            <ul>{report.items.map((i, k) => (
              <li key={k}>{i.hinted ? <>Already hinted: <strong>{i.item}</strong> for {i.receiver} is at <strong>{i.location}</strong> in {i.finder}'s world.</>
                : <>Hint for <strong>{i.item}</strong> for {i.receiver}.</>}</li>
            ))}</ul>
          </>)}
          {report.status !== "no_zip" && report.missing.length > 0 && <p class="mut">Could not read: {report.missing.join(", ")}. Their checks are left out.</p>}
          <button class="secondary" onClick={() => { setStep("idle"); setReport(undefined); }}>Close</button>
        </div>
      )}
    </div>
  );
}

function Home({ s, onPicked }: { s: Session; onPicked: (t: LockedTarget[], mode: Mode, game: GameDef) => void }) {
  const others = s.players;
  const [slot, setSlot] = useState(s.mySlot);
  const [gameId, setGameId] = useState(gameById(prefs.get("game")).id);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState("");
  const zipMode = !!s.index;
  const def = gameById(gameId);
  const apGame = others.find((p) => p.slot === slot)?.game ?? "";

  useEffect(() => {
    if (query.trim().length < 2) return setHits([]);
    setHits(zipMode
      ? s.store.searchItems(apGame, query, s.index!.itemIdsFor(slot), 12)
      : s.store.searchLocations(apGame, query, s.main.room.missingIds().length && slot === s.mySlot ? s.main.room.missingIds() : null, 12));
  }, [query, slot]);

  async function run(req: HintRequest, mode: Mode) {
    setBusy(true); setMsg("");
    try {
      const r = await s.pickMany(req, mode === "triple" ? 3 : 1);
      if (r.targets.length) onPicked(r.targets, mode, def);
      else setMsg(r.reason ?? "Nothing left to hint.");
    } catch (e) { setMsg(e instanceof Error ? e.message : String(e)); } finally { setBusy(false); }
  }
  const lvl = def.levels;
  return (
    <div>
      <div class="card">
        <h2>Pick a game</h2>
        <div class="chips" role="radiogroup" aria-label="Game">
          {GAMES.map((g) => (
            <button key={g.id} role="radio" aria-checked={g.id === gameId} class={`chip ${g.id === gameId ? "on" : ""}`}
                    onClick={() => { setGameId(g.id); prefs.set("game", g.id); }}>{g.name}</button>
          ))}
        </div>
        <p class="mut">{def.blurb}</p>
        <label for="f-for">Hint for</label>
        <select id="f-for" value={slot} onChange={(e) => { setSlot(Number(e.currentTarget.value)); setHits([]); }}>
          {others.map((p) => <option key={p.slot} value={p.slot}>{p.alias} ({p.game})</option>)}
        </select>
        <div class="tiers">
          <button class="tier" disabled={busy} onClick={() => run({ kind: "random", slot }, "random")}>Random hint<small>{lvl[0]}</small></button>
          <button class="tier" disabled={busy} onClick={() => run({ kind: "random_progression", slot }, "random_progression")}>Random progression<small>{lvl[1]}</small></button>
          <button class="tier expert" disabled={busy} onClick={() => run({ kind: "random", slot }, "triple")}>Expert: 3 random hints<small>{lvl[3]}</small></button>
        </div>
      </div>
      <div class="card">
        <h2>{zipMode ? "Choose an item" : "Choose a location"} · hard ({lvl[2]})</h2>
        <input type="text" aria-label="Search" placeholder={zipMode ? "Search items this player still needs" : "Search locations"} value={query} onInput={(e) => setQuery(e.currentTarget.value)} />
        {hits.map((h) => (
          <div class="row" key={h.id} style={{ marginTop: 6 }}>
            <span class="grow">{h.name}</span>
            <button disabled={busy} onClick={() => run(zipMode ? { kind: "selected_item", receiving_slot: slot, item_id: h.id } : { kind: "selected_location", slot, location_id: h.id }, "selected")}>Play</button>
          </div>
        ))}
        {!zipMode && <p class="mut">No spoiler zip loaded: you pick a location. Load the seed zip on the connect screen to pick an item instead.</p>}
      </div>
      {msg && <p class="err">{msg}</p>}
      <Stuck s={s} />
    </div>
  );
}
