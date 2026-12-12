import { useEffect, useState } from "preact/hooks";
import { currentAnswer, debugOn } from "../app/debug";

/** Shows the answer to the open puzzle while debug mode is on (see app/debug.ts). Renders nothing otherwise. */
export function DebugPanel() {
  const on = debugOn.value;
  const [text, setText] = useState("");
  useEffect(() => {
    if (!on) return;
    let alive = true;
    let busy = false;
    const refresh = () => {
      if (busy) return; // a slow Stockfish answer must not pile up
      busy = true;
      currentAnswer().then((t) => { if (alive) setText(t); }, (e) => { if (alive) setText(`Could not work this out: ${String(e)}`); }).finally(() => { busy = false; });
    };
    refresh();
    const timer = setInterval(refresh, 700);
    return () => { alive = false; clearInterval(timer); };
  }, [on]);
  if (!on) return null;
  return <pre class="card" role="status" aria-label="Debug answer" style={{ whiteSpace: "pre-wrap", fontFamily: "monospace", fontSize: "12px", overflowX: "auto" }}>{text}</pre>;
}
