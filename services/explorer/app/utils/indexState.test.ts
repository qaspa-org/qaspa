import { createRefreshCoalescer, indexState, type ReadyResponse } from "./indexState";
import { afterEach, describe, expect, it, vi } from "vitest";

const ready = (status: ReadyResponse["status"], checks: Record<string, string>): ReadyResponse => ({
  status,
  checks,
  coverage: {},
});

describe("indexState", () => {
  it("maps /ready to distinct UI states", () => {
    expect(indexState(undefined, false)).toBe("loading");
    expect(indexState(undefined, true)).toBe("unavailable");
    expect(indexState(ready("ready", {}), false)).toBe("ready");
    expect(indexState(ready("not_ready", { database: "unavailable" }), false)).toBe("unavailable");
    expect(indexState(ready("not_ready", { database: "ok", chain: "wrong_chain" }), false)).toBe("wrong_chain");
    expect(indexState(ready("not_ready", { chain: "unverified" }), false)).toBe("incomplete_history");
    expect(indexState(ready("not_ready", { chain: "unconfigured" }), false)).toBe("unverified_chain");
    expect(indexState(ready("not_ready", { chain: "ok", node_chain: "unverified" }), false)).toBe("unverified_chain");
    expect(indexState(ready("not_ready", { chain: "ok", index_progress: "incomplete_history" }), false)).toBe("incomplete_history");
    expect(indexState(ready("not_ready", { chain: "ok", freshness: "node_behind_index" }), false)).toBe("stale");
    expect(indexState(ready("not_ready", { chain: "ok", freshness: "stale" }), false)).toBe("stale");
    expect(indexState(ready("not_ready", { chain: "ok", index_progress: "not_started" }), false)).toBe("not_ready");
  });
});

describe("createRefreshCoalescer", () => {
  afterEach(() => vi.useRealTimers());

  it("runs once for a burst of hints and again for a later hint", () => {
    vi.useFakeTimers();
    const run = vi.fn();
    const c = createRefreshCoalescer(run, 1000);
    for (let i = 0; i < 50; i++) c.hint(); // duplicate / out-of-order block events
    vi.advanceTimersByTime(999);
    expect(run).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(run).toHaveBeenCalledTimes(1);
    c.hint(); // a reconnect after a missed period
    vi.advanceTimersByTime(1000);
    expect(run).toHaveBeenCalledTimes(2);
    c.hint();
    c.cancel();
    vi.advanceTimersByTime(5000);
    expect(run).toHaveBeenCalledTimes(2);
  });
});
