import { useEffect, useState } from "react";
import { fetchActionDetail, fetchEventPayload, type ActionDetail } from "../api";
import { fileChanges } from "../diff";
import { clock, duration } from "../format";
import type { Step } from "../steps";
import { DiffView } from "./DiffView";

type Loaded =
  | { key: string; kind: "action"; detail: ActionDetail }
  | { key: string; kind: "event"; payload: unknown }
  | { key: string; kind: "error"; message: string };

const text = (v: unknown): string => (typeof v === "string" ? v : JSON.stringify(v, null, 2) ?? "");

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

export function Detail({ session, step }: { session: string; step: Step | null }) {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const key = step ? `${session}:${step.eventIndex}` : "";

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

  if (!step) return <div className="detail empty">Select a step.</div>;
  if (!loaded || loaded.key !== key) return <div className="detail muted">Loading...</div>;
  if (loaded.kind === "error") return <div className="detail bad">{loaded.message}</div>;
  if (loaded.kind === "event") {
    return (
      <div className="detail">
        <h2>{step.event}</h2>
        <div className="facts">
          <span>{clock(step.ts_ms)} UTC</span>
        </div>
        <h3>Payload</h3>
        <pre className="code">{text(loaded.payload)}</pre>
      </div>
    );
  }

  const { detail } = loaded;
  const a = detail.action;
  const input = detail.tool_input;
  const changes = fileChanges(a.tool, input);
  const command = typeof input?.command === "string" ? input.command : null;
  const failure = detail.error ?? detail.denied_reason;
  return (
    <div className="detail">
      <h2>
        {a.tool} <span className={`badge ${a.outcome}`}>{a.outcome}</span>
      </h2>
      <div className="facts">
        <span>{clock(a.start_ms)} UTC</span>
        <span>took {duration(a.duration_ms)}</span>
        {a.agent_id && <span>subagent {a.agent_id}</span>}
        <span className="mono">{a.tool_use_id}</span>
      </div>
      {command !== null ? (
        <>
          <h3>Command</h3>
          <pre className="code">{command}</pre>
        </>
      ) : (
        changes.length === 0 && (
          <>
            <h3>Input</h3>
            <pre className="code">{inputLines(input)}</pre>
          </>
        )
      )}
      {changes.length > 0 && (
        <>
          <h3>{changes[0]?.mode === "write" ? "File written" : "Changes"}</h3>
          {changes.map((c, i) => (
            <DiffView key={i} change={c} />
          ))}
        </>
      )}
      {failure && (
        <>
          <h3>{detail.error ? "Error" : "Denied"}</h3>
          <pre className="code err">{failure}</pre>
        </>
      )}
      {!failure && changes.length === 0 && responseText(detail) && (
        <>
          <h3>Result</h3>
          <pre className="code">{responseText(detail)}</pre>
        </>
      )}
    </div>
  );
}
