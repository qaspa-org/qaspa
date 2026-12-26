import type { ReadyResponse } from "./indexState";
import { listState, movePage, pageCount, pageOffset } from "./paging";
import { describe, expect, test } from "vitest";

const [FIRST, NEXT, PREVIOUS, LAST] = [0, 1, 2, 3];

describe("page numbers and offsets", () => {
  test.each([
    // total, pages, offset of the last page, rows on it
    [0, 1, 0, 0],
    [1, 1, 0, 1],
    [10, 1, 0, 10],
    [11, 2, 10, 1],
    [20, 2, 10, 10],
    [23, 3, 20, 3],
  ])("%i transactions, 10 per page", (total, pages, offset, rows) => {
    expect(pageCount(total, 10)).toBe(pages);
    const last = movePage(1, LAST, pages);
    expect(last).toBe(pages);
    expect(pageOffset(last, 10)).toBe(offset);
    expect(total - pageOffset(last, 10)).toBe(rows);
  });

  test("Last, then Previous with 23 transactions requests offsets 20 and 10", () => {
    const last = movePage(1, LAST, 3);
    const previous = movePage(last, PREVIOUS, 3);
    expect([pageOffset(last, 10), pageOffset(previous, 10)]).toEqual([20, 10]);
    expect(movePage(previous, NEXT, 3)).toBe(3);
    expect(movePage(last, FIRST, 3)).toBe(1);
    expect(movePage(last, NEXT, 3)).toBe(3);
    expect(movePage(1, PREVIOUS, 3)).toBe(1);
  });

  test.each([
    [49, 1],
    [50, 1],
    [51, 2],
    [125, 3],
  ])("%i outputs, 50 per page", (total, pages) => expect(pageCount(total, 50)).toBe(pages));

  test("no page lies beyond the API's largest offset, 100,000", () => {
    const pages = pageCount(1_000_000, 50);
    expect(pageOffset(pages, 50)).toBe(100_000);
    expect(pageOffset(pageCount(1_000_000, 10), 10)).toBe(100_000);
  });
});

describe("listState", () => {
  const ready = (claims: object, capabilities = "ok"): ReadyResponse => ({
    status: "ready",
    checks: { capabilities },
    coverage: { history_capabilities: claims },
  });
  const complete = ready({ address_history: "complete", current_funds: "indexed" });
  const index = { state: "ready" as const, ready: complete, current: true };
  const query = { isPlaceholderData: false, isError: false, isPaused: false };
  const empty = { ...query, data: { total: 0, rows: 0 } };
  const rows = { ...query, data: { total: 3, rows: 3 } };

  test("rows, loading, another page's rows and a page past the end", () => {
    expect(listState(rows, index, "current_funds")).toEqual({ kind: "rows" });
    expect(listState(query, index, "current_funds")).toEqual({ kind: "loading" });
    expect(listState({ ...rows, isPlaceholderData: true }, index, "current_funds")).toEqual({ kind: "loading" });
    expect(listState({ ...query, data: { total: 3, rows: 0 } }, index, "current_funds")).toEqual({ kind: "loading" });
  });

  test("a failure or lost network is never an empty list", () => {
    const failed = { kind: "failed", rows: false, invalid: false };
    expect(listState({ ...query, isError: true, status: 503 }, index, "address_history")).toEqual(failed);
    expect(listState({ ...query, isError: true }, index, "address_history")).toEqual(failed);
    expect(listState({ ...query, isPaused: true }, index, "address_history")).toEqual(failed);
    expect(listState({ ...rows, isPaused: true, isPlaceholderData: true }, index, "address_history")).toEqual(failed);
    expect(listState({ ...query, isError: true, status: 400 }, index, "address_history")).toEqual({
      ...failed,
      invalid: true,
    });
    expect(listState({ ...rows, isError: true, status: 503 }, index, "address_history")).toEqual({
      ...failed,
      rows: true,
    });
  });

  test.each(["address_history", "current_funds"] as const)(
    "an empty %s is verified only by a complete, current index",
    (view) => {
      expect(listState(empty, index, view)).toEqual({ kind: "verified_empty" });
      for (const other of [
        { ...index, current: false },
        { ...index, state: "stale" as const },
        { ...index, state: "unavailable" as const, ready: undefined },
        { ...index, ready: ready({ address_history: "incomplete", current_funds: "unavailable" }) },
        { ...index, ready: ready({ address_history: "complete_in_range" }) },
        { ...index, ready: ready({ address_history: "complete", current_funds: "indexed" }, "malformed") },
      ])
        expect(listState(empty, other, view).kind).toBe("unverified_empty");
    },
  );
});
