import type { ActionDetail } from "./api";

const rec = (v: unknown): Record<string, unknown> | null => (v && typeof v === "object" ? (v as Record<string, unknown>) : null);
const count = (text: string): number => (text === "" ? 0 : text.replace(/\n$/, "").split("\n").length);
const plural = (n: number, word: string) => `${n} ${n === 1 ? word : word.endsWith("ch") ? `${word}es` : `${word}s`}`;
const firstLine = (s: string) => s.trim().split("\n")[0] ?? "";

/** Cut `cwd/` from the front of paths so rows read `src/acme/http.py`. */
export function relative(text: string, cwd: string | null): string {
  if (!cwd) return text;
  const root = cwd.endsWith("/") ? cwd : `${cwd}/`;
  return text.startsWith(root) ? text.slice(root.length) : text;
}

/** One short result line for a finished tool call, such as "created, 41 lines". Null when nothing useful. */
export function resultLine(detail: ActionDetail): string | null {
  const { action, tool_input: input, tool_response: resp } = detail;
  const r = rec(resp);
  const fail = detail.error ?? detail.denied_reason;
  if (fail) return firstLine(fail);
  switch (action.tool) {
    case "Write": {
      const content = typeof input?.content === "string" ? input.content : "";
      return `${r?.type === "update" ? "overwritten" : "created"}, ${plural(count(content), "line")}`;
    }
    case "Edit":
    case "MultiEdit": {
      const edits = action.tool === "Edit" ? [input] : Array.isArray(input?.edits) ? (input.edits as Record<string, unknown>[]) : [];
      let added = 0;
      let removed = 0;
      for (const e of edits) {
        added += count(typeof e?.new_string === "string" ? e.new_string : "");
        removed += count(typeof e?.old_string === "string" ? e.old_string : "");
      }
      return `edited, +${added} -${removed}`;
    }
    case "Read": {
      const content = rec(r?.file)?.content;
      return typeof content === "string" ? `read ${plural(count(content), "line")}` : null;
    }
    case "Glob": {
      const names = r?.filenames;
      return Array.isArray(names) ? plural(names.length, "file") : null;
    }
    case "Grep": {
      const c = r?.content;
      return typeof c === "string" ? plural(count(c), "match") : null;
    }
    default: {
      const out = typeof r?.stdout === "string" ? r.stdout : typeof r?.result === "string" ? r.result : "";
      const line = firstLine(out);
      return line || (r && "stdout" in r ? "no output" : null);
    }
  }
}
