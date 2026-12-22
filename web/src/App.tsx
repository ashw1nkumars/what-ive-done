import { useEffect, useMemo, useRef, useState } from "react";
import {
  fetchActions,
  fetchEvents,
  fetchSessions,
  fetchStats,
  type Action,
  type EventRow,
  type SessionStats,
  type SessionSummary,
} from "./api";
import { Insights } from "./components/Insights";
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

const POLL_MS = 2000;

export function App() {
  const [sessions, setSessions] = useState<SessionSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selected, select] = useHashSession();
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [stats, setStats] = useState<{ id: string; value: SessionStats } | null>(null);
  const [view, setView] = useState<"replay" | "insights">("replay");
  const [live, setLive] = useState(false);
  const [focus, setFocus] = useState<{ id: string; n: number } | null>(null);

  useEffect(() => {
    fetchSessions().then(setSessions, (e: Error) => setError(e.message));
  }, []);

  const current = selected || sessions?.[sessions.length - 1]?.id || "";

  useEffect(() => {
    if (!current) return;
    let live = true;
    Promise.all([fetchEvents(current), fetchActions(current), fetchStats(current)]).then(
      ([events, actions, value]) => {
        if (!live) return;
        setLoaded({ id: current, events, actions });
        setStats({ id: current, value });
      },
      (e: Error) => live && setError(e.message),
    );
    return () => {
      live = false;
    };
  }, [current]);

  const loadedRef = useRef(loaded);
  useEffect(() => {
    loadedRef.current = loaded;
  }, [loaded]);

  // Live mode: poll for new events of the open session and for new sessions.
  useEffect(() => {
    if (!live || !current) return;
    let busy = false;
    const tick = async () => {
      if (busy) return;
      busy = true;
      try {
        const have = loadedRef.current?.id === current ? loadedRef.current.events.length : 0;
        const [list, fresh, actions, value] = await Promise.all([
          fetchSessions(),
          fetchEvents(current, have),
          fetchActions(current),
          fetchStats(current),
        ]);
        setSessions(list);
        setLoaded((prev) =>
          prev && prev.id === current ? { id: current, events: [...prev.events.slice(0, have), ...fresh], actions } : prev,
        );
        setStats({ id: current, value });
      } catch (e) {
        setError((e as Error).message);
      } finally {
        busy = false;
      }
    };
    const id = setInterval(tick, POLL_MS);
    return () => clearInterval(id);
  }, [live, current]);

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
          <label className="live" title="Poll for new events every two seconds">
            <span className={`dot ${live ? "on" : ""}`} />
            <input type="checkbox" checked={live} onChange={(e) => setLive(e.target.checked)} />
            Live
          </label>
          <div className="tabs">
            <button className={view === "replay" ? "on" : ""} onClick={() => setView("replay")}>Replay</button>
            <button className={view === "insights" ? "on" : ""} onClick={() => setView("insights")}>Insights</button>
          </div>
        </div>
        {error && <div className="empty bad">{error}</div>}
        {!ready && !error && current && <div className="empty">Loading...</div>}
        {ready && summary && (
          <div className="pane" hidden={view !== "replay"}>
            <Replay key={current} session={current} steps={steps} start={summary.first_ms} live={live} focus={focus} />
          </div>
        )}
        {ready && view === "insights" && stats?.id === current && (
          <Insights
            stats={stats.value}
            onOpen={(id) => {
              setFocus({ id, n: (focus?.n ?? 0) + 1 });
              setView("replay");
            }}
          />
        )}
      </main>
    </div>
  );
}
