import { collapseContext, diffLines, diffStat, type FileChange } from "../diff";

export function DiffView({ change, cwd }: { change: FileChange; cwd: string | null }) {
  const lines = diffLines(change.oldText, change.newText);
  const stat = diffStat(lines);
  const rows = change.mode === "write" ? lines : collapseContext(lines);
  const path = cwd && change.path.startsWith(`${cwd}/`) ? change.path.slice(cwd.length + 1) : change.path;
  return (
    <div className="diff">
      <div className="file">
        <span className="path">
          {path || "(no path)"} <span className="muted">{change.mode === "write" ? "write" : "edit"}</span>
        </span>
        <span className="stat">
          <span className="add">+{stat.added}</span> <span className="del">-{stat.removed}</span>
        </span>
      </div>
      <div className="body">
        {rows.map((row, i) =>
          "skipped" in row ? (
            <div key={i} className="dl skip">
              {row.skipped} unchanged lines
            </div>
          ) : (
            <div key={i} className={`dl ${row.kind}`}>
              <span className="n">{row.oldNo ?? ""}</span>
              <span className="n">{row.newNo ?? ""}</span>
              <span className="mk">{row.kind === "add" ? "+" : row.kind === "del" ? "-" : ""}</span>
              <span className="tx">{row.text}</span>
            </div>
          ),
        )}
      </div>
    </div>
  );
}
