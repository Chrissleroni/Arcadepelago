import { useEffect, useState } from "preact/hooks";
import { type Answer, currentAnswer, debugOn, subscribeDebug } from "../app/debug";
import { DebugOverlay } from "./DebugOverlay";

/** Shows the answer to the open puzzle while debug mode is on (see app/debug.ts). Renders nothing otherwise. */
export function DebugPanel() {
  const [on, setOn] = useState(debugOn.value);
  useEffect(() => subscribeDebug(() => setOn(debugOn.value)), []);
  const [answer, setAnswer] = useState<Answer>({ text: "", marks: [] });
  useEffect(() => {
    if (!on) return;
    let alive = true;
    let busy = false;
    const refresh = () => {
      if (busy) return; // a slow Stockfish answer must not pile up
      busy = true;
      currentAnswer().then((a) => { if (alive) setAnswer(a); }, (e) => { if (alive) setAnswer({ text: `Could not work this out:
        ${String(e)}`, marks: [] }); }).finally(() => { busy = false; });
    };
    refresh();
    const timer = setInterval(refresh, 700);
    return () => { alive = false; clearInterval(timer); };
  }, [on]);
  if (!on) return null;
  return (
    <>
      <p class="mut" role="status" aria-label="Debug answer" style={{ whiteSpace: "pre-wrap", fontFamily: "monospace", fontSize: "12px" }}>{answer.text}</p>
      <DebugOverlay answer={answer} />
    </>
  );
}
