import { useEffect, useMemo, useState } from "react";
import {
  fetchActions,
  fetchAllEvents,
  fetchSessions,
  type Action,
  type EventRow,
  type SessionSummary,
} from "./api";
import { Replay } from "./components/Replay";
import { dateTime, duration } from "./format";
import { buildSteps } from "./steps";

interface Loaded {
  id: string;
  events: EventRow[];
  actions: Action[];
}

function useHashSession(): [string, (id: string) => void] {
  const read = () => decodeURIComponent(window.location.hash.replace(/^#\/?/, ""));
  const [id, setId] = useState(read);
  useEffect(() => {
    const on = () => setId(read());
    window.addEventListener("hashchange", on);
    return () => window.removeEventListener("hashchange", on);
  }, []);
  return [id, (next) => (window.location.hash = `#/${encodeURIComponent(next)}`)];
}

export function App() {
  const [sessions, setSessions] = useState<SessionSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selected, select] = useHashSession();
  const [loaded, setLoaded] = useState<Loaded | null>(null);

  useEffect(() => {
    fetchSessions().then(setSessions, (e: Error) => setError(e.message));
  }, []);

  const current = selected || sessions?.[sessions.length - 1]?.id || "";

  useEffect(() => {
    if (!current) return;
    let live = true;
    Promise.all([fetchAllEvents(current), fetchActions(current)]).then(
      ([events, actions]) => live && setLoaded({ id: current, events, actions }),
      (e: Error) => live && setError(e.message),
    );
    return () => {
      live = false;
    };
  }, [current]);

  const steps = useMemo(
    () => (loaded && loaded.id === current ? buildSteps(loaded.events, loaded.actions) : []),
    [loaded, current],
  );
  const summary = sessions?.find((s) => s.id === current);
  const ready = loaded?.id === current;

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          what-ive-done <span>wid</span>
        </div>
        {sessions?.length === 0 && <div className="empty">No sessions recorded yet.</div>}
        {[...(sessions ?? [])].reverse().map((s) => (
          <div key={s.id} className={`session ${s.id === current ? "on" : ""}`} onClick={() => select(s.id)}>
            <div className="prompt">{s.first_prompt ?? s.id}</div>
            <div className="meta">
              <span>{dateTime(s.first_ms)}</span>
              <span>{duration(s.last_ms - s.first_ms)}</span>
              <span>{s.tool_calls} tools</span>
              {s.failed > 0 && <span className="bad">{s.failed} failed</span>}
            </div>
          </div>
        ))}
      </aside>
      <main className="main">
        <div className="head">
          <h1>{summary?.first_prompt ?? current ?? ""}</h1>
          <span className="muted mono">{summary?.cwd}</span>
        </div>
        {error && <div className="empty bad">{error}</div>}
        {!ready && !error && current && <div className="empty">Loading...</div>}
        {ready && summary && <Replay key={current} session={current} steps={steps} start={summary.first_ms} />}
      </main>
    </div>
  );
}
