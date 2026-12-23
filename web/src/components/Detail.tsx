import { useEffect, useState } from "react";
import { fetchActionDetail, fetchEventPayload, type ActionDetail } from "../api";
import { fileChanges } from "../diff";
import { clock, duration, toolColor } from "../format";
import type { Step } from "../steps";
import { DiffView } from "./DiffView";
import { Icon } from "./Icon";

type Loaded =
  | { key: string; kind: "action"; detail: ActionDetail }
  | { key: string; kind: "event"; payload: unknown }
  | { key: string; kind: "error"; message: string };

const text = (v: unknown): string => (typeof v === "string" ? v : (JSON.stringify(v, null, 2) ?? ""));

/** Primitive fields as `key: value` lines; nested values as compact JSON. */
function inputLines(input: Record<string, unknown> | null): string {
  if (!input) return "";
  return Object.entries(input)
    .map(([k, v]) => `${k}: ${typeof v === "string" ? v : JSON.stringify(v)}`)
    .join("\n");
}

function responseText(detail: ActionDetail): string {
  const r = detail.tool_response;
  if (r && typeof r === "object") {
    const o = r as Record<string, unknown>;
    const file = o.file as Record<string, unknown> | undefined;
    if (typeof file?.content === "string") return file.content;
    if (typeof o.stdout === "string" || typeof o.stderr === "string") {
      return [o.stdout, o.stderr].filter((s) => typeof s === "string" && s).join("\n");
    }
  }
  return r == null ? "" : text(r);
}

const TABS = ["Changes", "Input", "Result", "Raw"] as const;
type Tab = (typeof TABS)[number];

function CopyId({ id }: { id: string }) {
  const [done, setDone] = useState(false);
  useEffect(() => {
    if (!done) return;
    const t = setTimeout(() => setDone(false), 1500);
    return () => clearTimeout(t);
  }, [done]);
  return (
    <span className="idrow">
      <span className="id" title={id}>
        {id}
      </span>
      <button
        type="button"
        className="icon-btn"
        aria-label="Copy tool use id"
        onClick={() => navigator.clipboard?.writeText(id).then(() => setDone(true), () => undefined)}
      >
        <Icon name={done ? "check" : "copy"} />
      </button>
      <span className="sr" aria-live="polite">
        {done ? "Copied" : ""}
      </span>
    </span>
  );
}

function ActionBody({ detail, cwd }: { detail: ActionDetail; cwd: string | null }) {
  const a = detail.action;
  const input = detail.tool_input;
  const changes = fileChanges(a.tool, input);
  const failure = detail.error ?? detail.denied_reason;
  const [picked, setPicked] = useState<Tab | null>(null);
  const tab: Tab = picked ?? (changes.length > 0 ? "Changes" : "Result");
  const command = typeof input?.command === "string" ? input.command : null;
  const out = responseText(detail);

  const onKey = (e: React.KeyboardEvent) => {
    const at = TABS.indexOf(tab);
    const next = e.key === "ArrowRight" ? at + 1 : e.key === "ArrowLeft" ? at - 1 : null;
    if (next === null) return;
    e.preventDefault();
    const to = TABS[(next + TABS.length) % TABS.length]!;
    setPicked(to);
    (e.currentTarget.querySelector(`[data-tab="${to}"]`) as HTMLElement | null)?.focus();
  };

  return (
    <>
      <header className="dhead">
        <div className="dtitle">
          <span className="dtool" style={{ color: toolColor(a.tool) }}>
            {a.tool}
          </span>
          <span className={`pill ${a.outcome}`}>{a.outcome}</span>
        </div>
        <div className="facts">
          <span>{clock(a.start_ms)} UTC</span>
          <span>{duration(a.duration_ms)}</span>
          {a.agent_id && <span>subagent {a.agent_id}</span>}
        </div>
        {a.tool_use_id && <CopyId id={a.tool_use_id} />}
      </header>
      <div className="tabs" role="tablist" aria-label="Call details" onKeyDown={onKey}>
        {TABS.map((t) => (
          <button
            key={t}
            type="button"
            role="tab"
            id={`tab-${t}`}
            data-tab={t}
            aria-selected={tab === t}
            aria-controls="tabpanel"
            tabIndex={tab === t ? 0 : -1}
            className={tab === t ? "on" : ""}
            onClick={() => setPicked(t)}
          >
            {t}
          </button>
        ))}
      </div>
      <div className="panel" role="tabpanel" id="tabpanel" aria-labelledby={`tab-${tab}`}>
        {tab === "Changes" &&
          (changes.length > 0 ? (
            changes.map((c, i) => <DiffView key={i} change={c} cwd={cwd} />)
          ) : (
            <p className="none">This call changed no files.</p>
          ))}
        {tab === "Input" && <pre className="code">{command ?? inputLines(input) ?? ""}</pre>}
        {tab === "Result" &&
          (failure ? (
            <pre className="code err">{failure}</pre>
          ) : out ? (
            <pre className="code">{out}</pre>
          ) : (
            <p className="none">No output.</p>
          ))}
        {tab === "Raw" && (
          <pre className="code">
            {text({
              tool_input: input,
              tool_response: detail.tool_response,
              error: detail.error,
              denied_reason: detail.denied_reason,
            })}
          </pre>
        )}
      </div>
    </>
  );
}

export function Detail({ session, step, cwd }: { session: string; step: Step | null; cwd: string | null }) {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const key = step ? `${session}:${step.eventIndex}:${step.action?.outcome ?? ""}` : "";

  useEffect(() => {
    if (!step) return;
    let live = true;
    const done = (v: Loaded) => live && setLoaded(v);
    const id = step.action?.tool_use_id;
    const load = id
      ? fetchActionDetail(session, id).then((detail) => done({ key, kind: "action", detail }))
      : fetchEventPayload(session, step.eventIndex).then((payload) => done({ key, kind: "event", payload }));
    load.catch((e: Error) => done({ key, kind: "error", message: e.message }));
    return () => {
      live = false;
    };
  }, [session, step, key]);

  if (!step) return <div className="detail-empty">Select a step to inspect it.</div>;
  if (!loaded || loaded.key !== key)
    return (
      <div className="detail" aria-busy="true">
        <div className="skel" style={{ width: "40%", height: 20, margin: "var(--sp-4) 0 var(--sp-2)" }} />
        <div className="skel" style={{ width: "70%", height: 14 }} />
        <div className="skel" style={{ width: "100%", height: 120, marginTop: "var(--sp-6)" }} />
      </div>
    );
  if (loaded.kind === "error") return <div className="detail-empty failed">{loaded.message}</div>;
  if (loaded.kind === "event") {
    return (
      <div className="detail">
        <header className="dhead">
          <div className="dtitle">
            <span className="dtool muted">{step.event}</span>
          </div>
          <div className="facts">
            <span>{clock(step.ts_ms)} UTC</span>
          </div>
        </header>
        <div className="panel">
          <pre className="code">{text(loaded.payload)}</pre>
        </div>
      </div>
    );
  }
  return (
    <div className="detail">
      <ActionBody key={key} detail={loaded.detail} cwd={cwd} />
    </div>
  );
}
