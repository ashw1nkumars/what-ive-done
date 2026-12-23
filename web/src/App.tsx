import { useCallback, useEffect, useMemo, useRef, useState } from "react";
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
import { Pulse } from "./components/Pulse";
import { Replay } from "./components/Replay";
import { Shortcuts } from "./components/Shortcuts";
import { EmptyState, MainSkeleton, Unreachable } from "./components/States";
import { Summary } from "./components/Summary";
import { dateTime, duration } from "./format";
import { buildSteps } from "./steps";
import { TranscriptSkeleton } from "./components/Transcript";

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
const ARRIVING_MS = 4000;

export function App() {
  const [sessions, setSessions] = useState<SessionSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [selected, select] = useHashSession();
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [stats, setStats] = useState<{ id: string; value: SessionStats } | null>(null);
  const [view, setView] = useState<"replay" | "insights">("replay");
  const [live, setLive] = useState(false);
  const [arriving, setArriving] = useState(false);
  const [help, setHelp] = useState(false);
  const [focus, setFocus] = useState<{ id: string; n: number } | null>(null);
  const idle = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => {
    fetchSessions().then(setSessions, (e: Error) => setError(e.message));
  }, [attempt]);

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
  }, [current, attempt]);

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
        if (fresh.length > 0) {
          setArriving(true);
          clearTimeout(idle.current);
          idle.current = setTimeout(() => setArriving(false), ARRIVING_MS);
        }
      } catch (e) {
        setError((e as Error).message);
      } finally {
        busy = false;
      }
    };
    const id = setInterval(tick, POLL_MS);
    return () => {
      clearInterval(id);
      clearTimeout(idle.current);
      setArriving(false);
    };
  }, [live, current]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (t.tagName === "INPUT" || t.tagName === "TEXTAREA") return;
      if (e.key === "?") {
        e.preventDefault();
        setHelp((h) => !h);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const retry = useCallback(() => {
    setError(null);
    setAttempt((n) => n + 1);
  }, []);

  const steps = useMemo(
    () => (loaded && loaded.id === current ? buildSteps(loaded.events, loaded.actions) : []),
    [loaded, current],
  );
  const summary = sessions?.find((s) => s.id === current);
  const ready = loaded?.id === current;
  const currentStats = stats?.id === current ? stats.value : null;
  const none = sessions?.length === 0;

  return (
    <div className="app">
      <aside className="sidebar" aria-label="Sessions">
        <div className="brand">
          <span className="logo">wid</span>
          <span className="muted">what-ive-done</span>
        </div>
        <nav className="slist">
          {!sessions && !error && Array.from({ length: 4 }, (_, i) => <div key={i} className="session skel-row"><div className="skel" style={{ width: "80%", height: 12 }} /><div className="skel" style={{ width: "50%", height: 10, marginTop: 8 }} /></div>)}
          {[...(sessions ?? [])].reverse().map((s) => (
            <button key={s.id} type="button" className={`session ${s.id === current ? "on" : ""}`} aria-current={s.id === current} onClick={() => select(s.id)}>
              <span className="prompt">{s.first_prompt ?? s.id}</span>
              <span className="meta">
                <span>{dateTime(s.first_ms)}</span>
                <span>{duration(s.last_ms - s.first_ms)}</span>
                <span>{s.tool_calls} tools</span>
                {s.failed > 0 && <span className="failed">{s.failed} failed</span>}
              </span>
            </button>
          ))}
        </nav>
        <button type="button" className="hint" onClick={() => setHelp(true)}>
          <kbd>?</kbd> shortcuts
        </button>
      </aside>
      <main className="main">
        {sessions && sessions.length > 0 && (
          <label className="session-pick">
            <span className="sr">Session</span>
            <select value={current} onChange={(e) => select(e.target.value)}>
              {[...sessions].reverse().map((s) => (
                <option key={s.id} value={s.id}>
                  {dateTime(s.first_ms)}  {s.first_prompt ?? s.id}
                </option>
              ))}
            </select>
          </label>
        )}
        {error && <Unreachable message={error} onRetry={retry} />}
        {!error && none && <EmptyState />}
        {!error && !none && (
          <>
            <header className="head">
              <div className="headtext">
                {summary || !sessions ? <Summary stats={currentStats} /> : null}
                <p className="prompt-line">
                  {summary ? (
                    <>
                      <span className="ptext">{summary.first_prompt ?? summary.id}</span>
                      {summary.cwd && <span className="cwd">{summary.cwd}</span>}
                    </>
                  ) : (
                    <span className="skel" style={{ width: 280, height: 14 }} aria-hidden="true" />
                  )}
                </p>
              </div>
              <div className="headctl">
                <div className="livebox">
                  <button type="button" role="switch" aria-checked={live} className={`chip live ${live ? "on" : ""}`} onClick={() => setLive(!live)} title="Poll for new events every two seconds">
                    Live
                  </button>
                  <Pulse active={live && arriving} />
                  <span className={`livelabel ${live && arriving ? "on" : ""}`}>{live && arriving ? "live" : "idle"}</span>
                </div>
                <div className="tabs" role="tablist" aria-label="View">
                  <button type="button" role="tab" aria-selected={view === "replay"} className={view === "replay" ? "on" : ""} onClick={() => setView("replay")}>
                    Replay
                  </button>
                  <button type="button" role="tab" aria-selected={view === "insights"} className={view === "insights" ? "on" : ""} onClick={() => setView("insights")}>
                    Insights
                  </button>
                </div>
              </div>
            </header>
            {!ready && (
              <div className="body">
                <MainSkeleton />
                <TranscriptSkeleton />
              </div>
            )}
            {ready && summary && (
              <div className="pane" hidden={view !== "replay"}>
                <Replay key={current} session={current} steps={steps} start={summary.first_ms} cwd={summary.cwd} live={live} active={view === "replay" && !help} focus={focus} />
              </div>
            )}
            {ready && view === "insights" && currentStats && (
              <Insights
                stats={currentStats}
                cwd={summary?.cwd ?? null}
                onOpen={(id) => {
                  setFocus({ id, n: (focus?.n ?? 0) + 1 });
                  setView("replay");
                }}
              />
            )}
          </>
        )}
      </main>
      {help && <Shortcuts onClose={() => setHelp(false)} />}
    </div>
  );
}
