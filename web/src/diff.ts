export type DiffKind = "same" | "add" | "del";

export interface DiffLine {
  kind: DiffKind;
  text: string;
  /** 1-based line numbers in the old and new text; null where the line is absent. */
  oldNo: number | null;
  newNo: number | null;
}

const split = (s: string): string[] => (s === "" ? [] : s.replace(/\n$/, "").split("\n"));

/** Line diff by longest common subsequence. Edits are small, so O(n*m) is fine. */
export function diffLines(oldText: string, newText: string): DiffLine[] {
  const a = split(oldText);
  const b = split(newText);
  const lcs: number[][] = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      lcs[i]![j] = a[i] === b[j] ? lcs[i + 1]![j + 1]! + 1 : Math.max(lcs[i + 1]![j]!, lcs[i]![j + 1]!);
    }
  }
  const out: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) {
      out.push({ kind: "same", text: a[i]!, oldNo: i + 1, newNo: j + 1 });
      i++;
      j++;
    } else if (i < a.length && (j === b.length || lcs[i + 1]![j]! >= lcs[i]![j + 1]!)) {
      out.push({ kind: "del", text: a[i]!, oldNo: i + 1, newNo: null });
      i++;
    } else {
      out.push({ kind: "add", text: b[j]!, oldNo: null, newNo: j + 1 });
      j++;
    }
  }
  return out;
}

export interface DiffStat {
  added: number;
  removed: number;
}

export const diffStat = (lines: DiffLine[]): DiffStat => ({
  added: lines.filter((l) => l.kind === "add").length,
  removed: lines.filter((l) => l.kind === "del").length,
});

/** Drop long unchanged runs, keeping `context` lines around each change. */
export function collapseContext(lines: DiffLine[], context = 3): (DiffLine | { skipped: number })[] {
  const keep = new Array<boolean>(lines.length).fill(false);
  lines.forEach((l, i) => {
    if (l.kind === "same") return;
    for (let k = Math.max(0, i - context); k <= Math.min(lines.length - 1, i + context); k++) keep[k] = true;
  });
  const out: (DiffLine | { skipped: number })[] = [];
  let skipped = 0;
  lines.forEach((l, i) => {
    if (keep[i]) {
      if (skipped > 0) out.push({ skipped });
      skipped = 0;
      out.push(l);
    } else {
      skipped++;
    }
  });
  if (skipped > 0) out.push({ skipped });
  return out;
}

export interface FileChange {
  path: string;
  /** "edit" shows old against new; "write" shows the whole file as added. */
  mode: "edit" | "write";
  oldText: string;
  newText: string;
}

type Input = Record<string, unknown> | null;

const str = (v: unknown): string => (typeof v === "string" ? v : "");

/** File changes described by a tool input: Edit, MultiEdit and Write. */
export function fileChanges(tool: string, input: Input): FileChange[] {
  if (!input) return [];
  const path = str(input.file_path);
  if (tool === "Write") return [{ path, mode: "write", oldText: "", newText: str(input.content) }];
  if (tool === "Edit") return [{ path, mode: "edit", oldText: str(input.old_string), newText: str(input.new_string) }];
  if (tool === "MultiEdit" && Array.isArray(input.edits)) {
    return input.edits.map((e: Record<string, unknown>) => ({
      path,
      mode: "edit" as const,
      oldText: str(e.old_string),
      newText: str(e.new_string),
    }));
  }
  return [];
}
