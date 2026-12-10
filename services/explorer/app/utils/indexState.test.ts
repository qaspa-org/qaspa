import {
  balanceLabel,
  createIndexRefresher,
  createRefreshCoalescer,
  INDEX_STATE_TEXT,
  indexState,
  indexStateText,
  QUERY_DEFAULTS,
  type ReadyResponse,
} from "./indexState";
import { QueryClient, QueryObserver } from "@tanstack/react-query";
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

// /ready as services/api/cmd/api/ready.go returns it while the node is stopped: the indexer recorded
// source_unavailable (SourceFollower) and the API cannot read the node's DAA score.
const nodeDown = (incomplete_reason = "source_unavailable", extra: Record<string, string> = {}): ReadyResponse => ({
  status: "not_ready",
  checks: {
    database: "ok",
    schema: "ok",
    index_progress: incomplete_reason ? "incomplete_history" : "ok",
    chain: "ok",
    node_chain: "unverified",
    freshness: "unknown",
    capabilities: incomplete_reason ? "incomplete" : "ok",
    ...extra,
  },
  coverage: {
    history_from_genesis: true,
    cursor: "c0ffee",
    cursor_daa_score: 4321,
    network_name: "kaspa-devnet",
    ...(incomplete_reason ? { incomplete_reason } : {}),
  },
});

describe("node unavailable", () => {
  const text =
    "Node unavailable — indexing is paused. Showing data indexed up to DAA 4321; it resumes automatically when the node returns.";

  it("names a stopped node instead of incomplete history", () => {
    expect(indexState(nodeDown(), false)).toBe("node_unavailable");
    // the API lost the node before the indexer recorded the gap
    expect(indexState(nodeDown(""), false)).toBe("node_unavailable");
    // the indexer lost the node, the API still reaches it
    expect(indexState(nodeDown("source_unavailable", { node_chain: "ok", freshness: "ok" }), false)).toBe(
      "node_unavailable",
    );
    expect(indexStateText("node_unavailable", nodeDown())).toBe(text);
    expect(balanceLabel("node_unavailable", nodeDown(), 0n)).toEqual({
      kind: "not_verified",
      text: `Not verified: ${text}`,
    });
  });

  it("says what is indexed even without a cursor DAA score", () => {
    const r = nodeDown();
    delete r.coverage.cursor_daa_score;
    expect(indexStateText("node_unavailable", r)).toBe(
      "Node unavailable — indexing is paused. Showing data indexed so far; it resumes automatically when the node returns.",
    );
  });

  it("keeps every other failure's own state while the node is down", () => {
    const api = (r: ReadyResponse) => indexState(r, false);
    expect(indexState(undefined, true)).toBe("unavailable");
    expect(api(nodeDown("source_unavailable", { database: "unavailable" }))).toBe("unavailable");
    expect(api(nodeDown("source_unavailable", { chain: "wrong_chain" }))).toBe("wrong_chain");
    // a pruned index (history not from genesis) is incomplete history, node or not
    expect(api(nodeDown("source_unavailable", { chain: "unverified" }))).toBe("incomplete_history");
    expect(api(nodeDown("", { chain: "unverified" }))).toBe("incomplete_history");
    // a real coverage gap next to the outage, or another source reason, stays incomplete history
    expect(api(nodeDown("source_unavailable,mapper_gap"))).toBe("incomplete_history");
    expect(api(nodeDown("source_lagging"))).toBe("incomplete_history");
    expect(api(nodeDown("source_wrong_chain"))).toBe("incomplete_history");
    expect(api(nodeDown("source_history_unavailable"))).toBe("incomplete_history");
    // claims or metadata that do not hold are not explained away by the outage
    expect(api(nodeDown("source_unavailable", { capabilities: "malformed" }))).toBe("incomplete_history");
    expect(api(nodeDown("source_unavailable", { capabilities: "inconsistent" }))).toBe("incomplete_history");
    expect(api(nodeDown("source_unavailable", { coverage: "inconsistent" }))).toBe("incomplete_history");
    expect(api(nodeDown("", { schema: "outdated" }))).toBe("unverified_chain");
    expect(api(nodeDown("", { chain: "unconfigured", node_chain: "unconfigured" }))).toBe("unverified_chain");
    // an index that never started, or whose cursor block is missing, is not "paused"
    expect(api(nodeDown("", { index_progress: "not_started" }))).toBe("unverified_chain");
    // a reachable node: stale or behind keeps its message
    expect(api(nodeDown("", { node_chain: "ok", freshness: "stale" }))).toBe("stale");
    expect(api(nodeDown("", { node_chain: "ok", freshness: "node_behind_index" }))).toBe("stale");
  });

  it("leaves the other states' texts unchanged", () => {
    const others = ["unavailable", "wrong_chain", "incomplete_history", "unverified_chain", "stale", "not_ready"] as const;
    for (const s of others) expect(indexStateText(s, nodeDown())).toBe(INDEX_STATE_TEXT[s]);
    expect(INDEX_STATE_TEXT.incomplete_history).toMatch(/^The index does not have complete acceptance history\./);
    expect(INDEX_STATE_TEXT.unavailable).toBe(
      "Indexer data is unavailable. Values shown may be missing or out of date.",
    );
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

describe("socket hints refetch REST", () => {
  afterEach(() => vi.useRealTimers());

  it("ignores duplicate and out-of-order events and converges to REST after a missed hint", async () => {
    vi.useFakeTimers();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const rest = { balance: "100" }; // what GET /addresses/:a/balance answers now
    let balanceFetches = 0;
    let marketFetches = 0;
    const balance = new QueryObserver(client, {
      queryKey: ["addresses", { address: "a" }],
      queryFn: async () => {
        balanceFetches++;
        return { ...rest };
      },
    });
    const market = new QueryObserver(client, {
      queryKey: ["marketData"],
      queryFn: async () => ++marketFetches,
    });
    const unsubscribe = [balance.subscribe(() => {}), market.subscribe(() => {})];
    await vi.advanceTimersByTimeAsync(0);
    expect(balance.getCurrentResult().data).toEqual({ balance: "100" });
    expect(balanceFetches).toBe(1);

    const refresher = createIndexRefresher(client, 1500);
    // The socket handler receives the event payload; it must never become the shown balance.
    const onSocketEvent: (event: unknown) => void = refresher.onBlockEvent;
    rest.balance = "130";
    for (const event of [
      { block_hash: "b2", blueScore: "2", balance: "999" },
      { block_hash: "b2", blueScore: "2", balance: "999" }, // duplicate
      { block_hash: "b1", blueScore: "1", balance: "1" }, // out of order
    ]) {
      onSocketEvent(event);
    }
    await vi.advanceTimersByTimeAsync(1500);
    expect(balanceFetches).toBe(2); // one refetch for the burst, no double count
    expect(balance.getCurrentResult().data).toEqual({ balance: "130" });

    // A missed hint: REST moved on and no event arrived. Nothing is guessed meanwhile ...
    rest.balance = "160";
    await vi.advanceTimersByTimeAsync(10_000);
    expect(balance.getCurrentResult().data).toEqual({ balance: "130" });
    // ... and the reconnect (or the next event) refetches, converging to REST.
    refresher.onConnect();
    await vi.advanceTimersByTimeAsync(1500);
    expect(balanceFetches).toBe(3);
    expect(balance.getCurrentResult().data).toEqual({ balance: "160" });
    expect(marketFetches).toBe(1); // only indexed views are refetched

    refresher.onBlockEvent();
    refresher.cancel();
    await vi.advanceTimersByTimeAsync(5000);
    expect(balanceFetches).toBe(3);
    unsubscribe.forEach((u) => u());
    client.clear();
  });
});

describe("the Dashboard's indexed supply under the production query defaults", () => {
  afterEach(() => vi.useRealTimers());

  it("is refetched from REST on a block hint and a reconnect, and never on a timer", async () => {
    vi.useFakeTimers();
    // root.tsx's defaults (staleTime: Infinity, no refetch interval); only retries are off for the test
    const client = new QueryClient({ defaultOptions: { queries: { ...QUERY_DEFAULTS.queries, retry: false } } });
    const rest = { circulatingSompi: "500000000000" }; // what GET /info/coinsupply answers now
    let fetches = 0;
    // the Dashboard's query (Dashboard.tsx): same key, same REST answer, enabled while the supply is verified
    const supply = new QueryObserver(client, {
      queryKey: ["coinSupply"],
      queryFn: async () => {
        fetches++;
        return { ...rest };
      },
      enabled: true,
    });
    const unsubscribe = supply.subscribe(() => {});
    await vi.advanceTimersByTimeAsync(0);
    expect(supply.getCurrentResult().data).toEqual({ circulatingSompi: "500000000000" });

    const refresher = createIndexRefresher(client, 1500);
    // A reward is accepted: REST moves on. Without a hint nothing refetches it, however long the page stays open.
    rest.circulatingSompi = "550000000000";
    await vi.advanceTimersByTimeAsync(10 * 60_000);
    expect(fetches).toBe(1);
    // The block hint refetches the supply with the other indexed views; the event payload is not used.
    (refresher.onBlockEvent as (event: unknown) => void)({ block_hash: "b2", circulatingSompi: "999" });
    await vi.advanceTimersByTimeAsync(1500);
    expect(fetches).toBe(2);
    expect(supply.getCurrentResult().data).toEqual({ circulatingSompi: "550000000000" });

    // A missed hint is recovered by the reconnect.
    rest.circulatingSompi = "600000000000";
    refresher.onConnect();
    await vi.advanceTimersByTimeAsync(1500);
    expect(fetches).toBe(3);
    expect(supply.getCurrentResult().data).toEqual({ circulatingSompi: "600000000000" });

    refresher.cancel();
    unsubscribe();
    client.clear();
  });
});

describe("index recovery refetches REST", () => {
  afterEach(() => vi.useRealTimers());

  it("refetches indexed views once when the index is ready again after an outage, not on the first load", async () => {
    vi.useFakeTimers();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false, ...QUERY_DEFAULTS.queries } } });
    const rest = { up: true, balance: "100" };
    let fetches = 0;
    const balance = new QueryObserver(client, {
      queryKey: ["addresses", { address: "a" }],
      queryFn: async () => {
        fetches++;
        if (!rest.up) throw new Error("API unavailable");
        return { balance: rest.balance };
      },
    });
    const unsubscribe = balance.subscribe(() => {});
    await vi.advanceTimersByTimeAsync(0);
    expect(fetches).toBe(1);

    const refresher = createIndexRefresher(client, 1500);
    refresher.onIndexState("loading");
    refresher.onIndexState("ready"); // first answer: nothing to recover
    await vi.advanceTimersByTimeAsync(1500);
    expect(fetches).toBe(1);

    // The API goes away while a block hint arrives: that refetch fails, the view keeps an error.
    rest.up = false;
    refresher.onIndexState("unavailable");
    refresher.onBlockEvent();
    await vi.advanceTimersByTimeAsync(1500);
    expect(fetches).toBe(2);
    expect(balance.getCurrentResult().isError).toBe(true);

    // The API is back and has moved on; no further block hint arrives (the node is still down, say).
    rest.up = true;
    rest.balance = "130";
    refresher.onIndexState("not_ready");
    await vi.advanceTimersByTimeAsync(1500);
    expect(fetches).toBe(2);
    refresher.onIndexState("ready");
    await vi.advanceTimersByTimeAsync(1500);
    expect(fetches).toBe(3);
    expect(balance.getCurrentResult().data).toEqual({ balance: "130" });
    expect(balance.getCurrentResult().isError).toBe(false);

    refresher.onIndexState("ready"); // staying ready is not a recovery
    await vi.advanceTimersByTimeAsync(1500);
    expect(fetches).toBe(3);
    refresher.cancel();
    unsubscribe();
    client.clear();
  });
});

describe("balanceLabel", () => {
  const withFunds = (current_funds?: string, capabilities: string | null = "ok"): ReadyResponse => ({
    status: "ready",
    checks: capabilities === null ? {} : { capabilities },
    coverage: { history_capabilities: current_funds === undefined ? {} : { current_funds } },
  });

  it("labels a zero as verified only when the index is ready and can derive current funds", () => {
    expect(balanceLabel("ready", withFunds("indexed"), 0n)).toEqual({
      kind: "verified_zero",
      text: "Verified zero: the index is complete and current for this chain.",
    });
    expect(balanceLabel("ready", withFunds("indexed"), 5n)).toBeNull();
    expect(balanceLabel("ready", withFunds("unavailable"), 0n)?.kind).toBe("not_verified");
    expect(balanceLabel("incomplete_history", undefined, 0n)?.kind).toBe("not_verified");
    expect(balanceLabel("unavailable", undefined, 0n)?.kind).toBe("not_verified");
    expect(balanceLabel("loading", undefined, 0n)?.kind).toBe("not_verified");
  });

  it("never verifies a zero without a validated current-funds claim", () => {
    const notVerified = /^Not verified: The index did not report a validated claim/;
    // a legacy index without the record: ready, but no claim
    expect(balanceLabel("ready", ready("ready", {}), 0n)).toMatchObject({ kind: "not_verified", text: notVerified });
    expect(balanceLabel("ready", undefined, 0n)?.kind).toBe("not_verified");
    // a claim without current_funds (e.g. a malformed "{}")
    expect(balanceLabel("ready", withFunds(undefined), 0n)).toMatchObject({ kind: "not_verified", text: notVerified });
    // "indexed", but the API did not validate the record
    expect(balanceLabel("ready", withFunds("indexed", null), 0n)?.kind).toBe("not_verified");
    expect(balanceLabel("ready", withFunds("indexed", "malformed"), 0n)?.kind).toBe("not_verified");
    expect(balanceLabel("ready", withFunds("indexed", "inconsistent"), 0n)?.kind).toBe("not_verified");
    // an unknown enum value
    expect(balanceLabel("ready", withFunds("maybe"), 0n)?.kind).toBe("not_verified");
    expect(balanceLabel("ready", withFunds(undefined), 5n)?.kind).toBe("not_verified");
  });

  it("labels a balance from a lagging index as stale", () => {
    const label = balanceLabel("stale", ready("not_ready", { freshness: "stale" }), 0n);
    expect(label?.kind).toBe("stale");
    expect(label?.text).toMatch(/^Stale balance: /);
    expect(balanceLabel("wrong_chain", undefined, 7n)?.text).toMatch(/^Not verified: /);
  });
});
