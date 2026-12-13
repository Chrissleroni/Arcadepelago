import { useEffect, useRef, useState } from "preact/hooks";
import type { Session } from "../app/session";
import { store as prefs } from "../app/storage";

const MIN_W = 280, DEFAULT_W = 340, WIDE_W = 620;
const maxW = () => Math.max(MIN_W, Math.min(760, Math.floor(window.innerWidth * 0.85)));
const clamp = (n: number) => Math.max(MIN_W, Math.min(maxW(), n));

/** Optional PartyLock side tab: minimise to an edge tab, widen with a button, or drag the left edge. */
export function Dock({ s }: { s: Session }) {
  const [open, setOpen] = useState(prefs.get("dock") === "open");
  const [width, setWidth] = useState(clamp(Number(prefs.get("dockw")) || DEFAULT_W));
  const [name, setName] = useState(prefs.get("partyslot") ?? "");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const drag = useRef<{ x: number; w: number }>();

  useEffect(() => { prefs.set("dock", open ? "open" : "min"); }, [open]);
  useEffect(() => { prefs.set("dockw", String(width)); }, [width]);

  const view = s.party?.view();
  const lost = !!s.partyClient && !s.partyClient.open;
  const openCount = view ? view.owners.reduce((n, o) => n + o.open_count, 0) : 0;
  const total = view ? view.owners.reduce((n, o) => n + o.total_count, 0) : 0;
  const wide = width >= (DEFAULT_W + WIDE_W) / 2;

  async function connect() {
    setBusy(true); setErr("");
    try { prefs.set("partyslot", name); await s.connectParty(name); }
    catch (e) { setErr(e instanceof Error ? e.message : String(e)); } finally { setBusy(false); }
  }

  if (!open) {
    return (
      <button class="dock-tab" aria-label="Open PartyLock panel" onClick={() => setOpen(true)}>
        <span>PartyLock</span>{view && <b>{openCount}/{total}</b>}
      </button>
    );
  }
  const room = s.partyClient?.room;
  const completeSet = new Set(view?.owners.flatMap((o) => o.slots.flatMap((sl) => sl.complete_ids)) ?? []);
  // completion checks are claimed per game below, so "Claim gifts" must leave them alone
  const missing = (room?.missingIds() ?? []).filter((id) => !completeSet.has(id));
  return (
    <aside class="dock" style={{ width }} aria-label="PartyLock panel">
      <div class="dock-grip" role="separator" aria-orientation="vertical" aria-label="Resize panel"
        onPointerDown={(e) => { drag.current = { x: e.clientX, w: width }; e.currentTarget.setPointerCapture(e.pointerId); }}
        onPointerMove={(e) => { if (drag.current) setWidth(clamp(drag.current.w + (drag.current.x - e.clientX))); }}
        onPointerUp={() => { drag.current = undefined; }} />
      <div class="dock-head">
        <strong>PartyLock</strong>
        {view && <span class="stamp">{openCount}/{total} open</span>}
        <span class="grow" />
        <button class="icon" aria-label={wide ? "Make panel narrower" : "Make panel wider"} onClick={() => setWidth(wide ? DEFAULT_W : clamp(WIDE_W))}>{wide ? "⇥" : "⇤"}</button>
        <button class="icon" aria-label="Minimise panel" onClick={() => setOpen(false)}>–</button>
      </div>
      <div class="dock-body">
        {!view ? (
          <div>
            <p class="mut">Optional. Connect the PartyLock slot to see who has what unlocked.</p>
            <label for="f-party">PartyLock slot name</label>
            <input id="f-party" type="text" value={name} onInput={(e) => setName(e.currentTarget.value)} />
            {err && <p class="err">{err}</p>}
            <div class="row"><button disabled={busy || !name} onClick={connect}>{busy ? "Connecting…" : "Connect PartyLock"}</button></div>
          </div>
        ) : (
          <div>
            {view.owners.map((o) => (
              <div class="owner" key={o.owner}>
                <div class="row"><strong class="grow">{o.owner}</strong><span class="mut">{o.open_count}/{o.total_count} slots</span></div>
                <div class="bar"><div style={{ width: `${o.total_weight ? (100 * o.open_weight) / o.total_weight : 100}%` }} /></div>
                <div class="slots">{o.slots.map((sl) => {
                  const todo = sl.complete_ids.filter((id) => !room?.isChecked(id));
                  return (
                    <span key={sl.slot} class={sl.open ? "" : "locked"}>
                      {sl.open ? "🔓" : "🔒"} {s.playerName(sl.slot)}
                      {sl.open && sl.complete_ids.length > 0 && (todo.length
                        ? <button class="mini" aria-label={`Mark ${s.playerName(sl.slot)} complete`}
                            onClick={() => s.partyClient!.send(s.core.locationChecksPacket(todo))}>Mark complete ({todo.length})</button>
                        : <b class="ok" title="Completion checks sent"> ✓ done</b>)}
                    </span>
                  );
                })}</div>
              </div>
            ))}
            {lost && (
              <p class="err" role="alert">The connection to the PartyLock slot was lost, so the buttons below cannot send anything.{" "}
                <a href="#" onClick={(e) => { e.preventDefault(); void connect(); }}>Reconnect</a></p>
            )}
            {s.partyNotice && <p class="err" role="alert">{s.partyNotice}</p>}
            <div class="row" style={{ marginTop: ".8rem" }}>
              <button disabled={!missing.length} onClick={() => s.partyClient!.send(s.core.locationChecksPacket(missing))}>Claim gifts ({missing.length})</button>
              <button class="secondary" disabled={!view.all_open} onClick={() => s.partyClient!.send(s.core.statusUpdatePacket(30))}>Report goal</button>
            </div>
            <p class="mut">Copies per slot: {view.copies}. <a href="#" onClick={(e) => { e.preventDefault(); s.disconnectParty(); }}>Disconnect</a></p>
          </div>
        )}
      </div>
    </aside>
  );
}
