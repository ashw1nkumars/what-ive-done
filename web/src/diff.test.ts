import { describe, expect, it } from "vitest";
import { collapseContext, diffLines, diffStat, fileChanges } from "./diff";

describe("diffLines", () => {
  it("marks added and removed lines with numbers", () => {
    const d = diffLines("a\nb\nc\n", "a\nB\nc\nd\n");
    expect(d.map((l) => `${l.kind}:${l.text}`)).toEqual(["same:a", "del:b", "add:B", "same:c", "add:d"]);
    expect(d[1]).toMatchObject({ oldNo: 2, newNo: null });
    expect(d[2]).toMatchObject({ oldNo: null, newNo: 2 });
    expect(diffStat(d)).toEqual({ added: 2, removed: 1 });
  });

  it("treats an empty old text as all additions", () => {
    const d = diffLines("", "x\ny\n");
    expect(d.every((l) => l.kind === "add")).toBe(true);
    expect(d).toHaveLength(2);
  });

  it("returns nothing for two empty texts and all same for equal texts", () => {
    expect(diffLines("", "")).toEqual([]);
    expect(diffStat(diffLines("a\nb", "a\nb"))).toEqual({ added: 0, removed: 0 });
  });
});

describe("collapseContext", () => {
  it("keeps context around changes and summarises the rest", () => {
    const old = Array.from({ length: 20 }, (_, i) => `l${i}`).join("\n");
    const out = collapseContext(diffLines(old, old.replace("l10", "X")), 2);
    expect(out.some((r) => "skipped" in r && r.skipped === 8)).toBe(true);
    expect(out.filter((r) => !("skipped" in r) && r.kind !== "same")).toHaveLength(2);
  });
});

describe("fileChanges", () => {
  it("reads Edit, Write and MultiEdit inputs", () => {
    expect(fileChanges("Edit", { file_path: "/a", old_string: "x", new_string: "y" })).toEqual([
      { path: "/a", mode: "edit", oldText: "x", newText: "y" },
    ]);
    expect(fileChanges("Write", { file_path: "/a", content: "hi" })[0]).toMatchObject({ mode: "write", newText: "hi" });
    const multi = fileChanges("MultiEdit", {
      file_path: "/a",
      edits: [{ old_string: "1", new_string: "2" }, { old_string: "3", new_string: "4" }],
    });
    expect(multi).toHaveLength(2);
  });

  it("ignores other tools and missing input", () => {
    expect(fileChanges("Bash", { command: "ls" })).toEqual([]);
    expect(fileChanges("Edit", null)).toEqual([]);
  });
});
