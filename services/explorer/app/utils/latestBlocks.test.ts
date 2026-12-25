import { describe, expect, it } from "vitest";
import { selectLatestBlocks } from "./latestBlocks";

const indexed = [{ hash: "indexed", timestamp: "1700000000000", blueScore: 123, txCount: 2 }];
const graph = [{ hash: "graph", timestampMs: "1700000000001" }];
const snapshot = [{ hash: "snapshot", timestampMs: "1700000000002" }];

describe("latest Explorer blocks", () => {
  it("prefers live graph rows, then snapshot rows", () => {
    expect(selectLatestBlocks(graph, snapshot, indexed)).toBe(graph);
    expect(selectLatestBlocks(undefined, snapshot, indexed)).toBe(snapshot);
  });
  it("keeps indexed rows when both DAG sources are unavailable", () => {
    const rows = selectLatestBlocks(undefined, undefined, indexed);
    expect(rows).toEqual([{ hash: "indexed", timestampMs: "1700000000000", blueScore: "123", txCount: 2 }]);
    expect(new Date(Number(rows[0].timestampMs)).toISOString()).toBe("2023-11-14T22:13:20.000Z");
  });
  it("does not invent rows or override an explicit empty graph", () => {
    expect(selectLatestBlocks(undefined, undefined, undefined)).toEqual([]);
    expect(selectLatestBlocks([], snapshot, indexed)).toEqual([]);
  });
});
