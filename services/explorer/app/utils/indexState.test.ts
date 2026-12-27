import {
  atCheckpoint,
  balanceLabel,
  CHECKPOINT_KEY,
  createChainGuard,
  createIndexRefresher,
  createRefreshCoalescer,
  INDEX_STATE_TEXT,
  indexState,
  indexStateText,
  onIndexedAnswer,
  QUERY_DEFAULTS,
  READY_QUERY,
  REFRESHING_TEXT,
  type IndexCheckpoint,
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
    expect(balanceLabel("node_unavailable", nodeDown(), 0n, true)).toEqual({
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
    expect(balanceLabel("ready", withFunds("indexed"), 0n, true)).toEqual({
      kind: "verified_zero",
      text: "Verified zero: the index is complete and current for this chain.",
    });
    expect(balanceLabel("ready", withFunds("indexed"), 5n, true)).toBeNull();
    expect(balanceLabel("ready", withFunds("unavailable"), 0n, true)?.kind).toBe("not_verified");
    expect(balanceLabel("incomplete_history", undefined, 0n, true)?.kind).toBe("not_verified");
    expect(balanceLabel("unavailable", undefined, 0n, true)?.kind).toBe("not_verified");
    expect(balanceLabel("loading", undefined, 0n, true)?.kind).toBe("not_verified");
  });

  it("never verifies a zero without a validated current-funds claim", () => {
    const notVerified = /^Not verified: The index did not report a validated claim/;
    // a legacy index without the record: ready, but no claim
    expect(balanceLabel("ready", ready("ready", {}), 0n, true)).toMatchObject({ kind: "not_verified", text: notVerified });
    expect(balanceLabel("ready", undefined, 0n, true)?.kind).toBe("not_verified");
    // a claim without current_funds (e.g. a malformed "{}")
    expect(balanceLabel("ready", withFunds(undefined), 0n, true)).toMatchObject({ kind: "not_verified", text: notVerified });
    // "indexed", but the API did not validate the record
    expect(balanceLabel("ready", withFunds("indexed", null), 0n, true)?.kind).toBe("not_verified");
    expect(balanceLabel("ready", withFunds("indexed", "malformed"), 0n, true)?.kind).toBe("not_verified");
    expect(balanceLabel("ready", withFunds("indexed", "inconsistent"), 0n, true)?.kind).toBe("not_verified");
    // an unknown enum value
    expect(balanceLabel("ready", withFunds("maybe"), 0n, true)?.kind).toBe("not_verified");
    expect(balanceLabel("ready", withFunds(undefined), 5n, true)?.kind).toBe("not_verified");
  });

  it("labels a balance from a lagging index as stale", () => {
    const label = balanceLabel("stale", ready("not_ready", { freshness: "stale" }), 0n, true);
    expect(label?.kind).toBe("stale");
    expect(label?.text).toMatch(/^Stale balance: /);
    expect(balanceLabel("wrong_chain", undefined, 7n, true)?.text).toMatch(/^Not verified: /);
  });
});

describe("a ready cursor that advances after the last block hint", () => {
  afterEach(() => vi.useRealTimers());

  // Regression: balance and supply (staleTime Infinity) were refetched only on block hints, reconnect or focus, while
  // /ready was polled on its own. The final block's hint can be handled before the indexer commits that block; with
  // no later block, /ready then reported the new cursor but nothing refetched the money, and the old answers were
  // labelled "Verified zero" / shown as the current indexed supply indefinitely.
  it("refetches balance and supply for the new cursor and certifies neither until they answered", async () => {
    vi.useFakeTimers();
    // root.tsx's defaults: indexed answers never refetch on a timer; only retries are off for the test
    const client = new QueryClient({ defaultOptions: { queries: { ...QUERY_DEFAULTS.queries, retry: false } } });
    // What the API answers now: the index is ready at c1, before the final payment's block is committed.
    const rest = {
      ready: { status: "ready", checks: { capabilities: "ok" }, coverage: { cursor: "c1" } } as ReadyResponse,
      balance: "0",
      supply: "500000000000",
    };
    rest.ready.coverage.history_capabilities = { current_funds: "indexed" };
    const fetched = { balance: 0, supply: 0 };
    const balance = new QueryObserver(client, {
      queryKey: ["addresses", { address: "a" }],
      queryFn: async () => (fetched.balance++, { balance: rest.balance }),
    });
    const supply = new QueryObserver(client, {
      queryKey: ["coinSupply"],
      queryFn: async () => (fetched.supply++, { circulatingSompi: rest.supply }),
    });
    const refresher = createIndexRefresher(client, 1500);
    // useIndexState's /ready poll; IndexStatus hands every answer's cursor to the refresher
    const ready = new QueryObserver(client, {
      ...READY_QUERY,
      queryFn: async () => structuredClone(rest.ready),
    });
    const unsubscribe = [
      balance.subscribe(() => {}),
      supply.subscribe(() => {}),
      ready.subscribe((r) => refresher.onCursor(r.data?.coverage?.cursor)),
    ];
    // what the address page and the Dashboard show (useIndexState's `current`)
    const shown = () => {
      const r = ready.getCurrentResult().data;
      const checkpoint = client.getQueryData<IndexCheckpoint>(CHECKPOINT_KEY);
      const cache = client.getQueryCache();
      const balanceCurrent = atCheckpoint(checkpoint, r, cache.find({ queryKey: ["addresses", { address: "a" }] }));
      const supplyCurrent = atCheckpoint(checkpoint, r, cache.find({ queryKey: ["coinSupply"], exact: true }));
      return {
        balance: balance.getCurrentResult().data?.balance,
        label: balanceLabel("ready", r, BigInt(balance.getCurrentResult().data?.balance ?? "0"), balanceCurrent)
          ?.kind,
        supply: supplyCurrent ? supply.getCurrentResult().data?.circulatingSompi : undefined,
      };
    };
    await vi.advanceTimersByTimeAsync(0);
    await vi.advanceTimersByTimeAsync(0);
    expect(shown()).toEqual({ balance: "0", label: "verified_zero", supply: "500000000000" });

    // The final block arrives: its hint is coalesced and the refetch runs before the indexer has committed it.
    refresher.onBlockEvent();
    await vi.advanceTimersByTimeAsync(1500);
    expect(shown()).toEqual({ balance: "0", label: "verified_zero", supply: "500000000000" });
    const before = { ...fetched };

    // The indexer commits: REST moves on and /ready reports cursor c2. No later block, no reconnect, no focus.
    rest.balance = "100000000";
    rest.supply = "550000000000";
    let release!: () => void;
    const held = new Promise<void>((r) => (release = r));
    // the balance refetch for c2 is slow; until it answers, the old zero is not certified for c2
    rest.ready = { ...rest.ready, coverage: { ...rest.ready.coverage, cursor: "c2" } };
    const slowBalance = balance.options.queryFn;
    balance.setOptions({
      ...balance.options,
      queryFn: async (ctx) => {
        await held;
        return (slowBalance as (c: typeof ctx) => Promise<{ balance: string }>)(ctx);
      },
    });
    // the /ready poll (READY_QUERY.refetchInterval; query-core runs no interval timer outside a browser)
    await vi.advanceTimersByTimeAsync(READY_QUERY.refetchInterval);
    await ready.refetch();
    expect(ready.getCurrentResult().data?.coverage.cursor).toBe("c2");
    expect(shown().balance).toBe("0");
    expect(shown().label).toBe("not_verified");
    expect(balanceLabel("ready", ready.getCurrentResult().data, 0n, false)?.text).toBe(
      `Not verified: ${REFRESHING_TEXT}`,
    );
    expect(shown().supply).toBe("550000000000"); // its refetch already answered for c2

    release();
    await vi.advanceTimersByTimeAsync(0);
    expect(shown()).toEqual({ balance: "100000000", label: undefined, supply: "550000000000" });
    expect(fetched).toEqual({ balance: before.balance + 1, supply: before.supply + 1 });

    // further /ready polls at the same cursor do not refetch the money again
    for (let i = 0; i < 4; i++) {
      await vi.advanceTimersByTimeAsync(READY_QUERY.refetchInterval);
      await ready.refetch();
    }
    expect(fetched).toEqual({ balance: before.balance + 1, supply: before.supply + 1 });
    refresher.cancel();
    unsubscribe.forEach((u) => u());
    client.clear();
  });

  it("does not certify a view whose refetch for the new cursor failed", () => {
    const ready = { status: "ready", checks: {}, coverage: { cursor: "c2" } } as ReadyResponse;
    const checkpoint = { cursor: "c2", answers: { h: 3 } };
    expect(atCheckpoint(checkpoint, ready, { queryHash: "h", state: { dataUpdateCount: 3 } } as never)).toBe(false);
    expect(atCheckpoint(checkpoint, ready, { queryHash: "h", state: { dataUpdateCount: 4 } } as never)).toBe(true);
    const answered = { queryHash: "h", state: { dataUpdateCount: 9 } } as never;
    expect(atCheckpoint({ ...checkpoint, cursor: "c1" }, ready, answered)).toBe(false);
    expect(atCheckpoint(undefined, ready, answered)).toBe(false);
    // a view first cached after the checkpoint counts from its first answer
    expect(atCheckpoint(checkpoint, ready, { queryHash: "new", state: { dataUpdateCount: 1 } } as never)).toBe(true);
  });
});

describe("a first load already reading the old cursor when /ready advances", () => {
  afterEach(() => vi.useRealTimers());

  // Regression: an address first opened at c1 with nothing cached starts its balance request, which reads zero at c1
  // and is still in flight when /ready reports c2. onCursor recorded 0 answers and invalidated, but query-core reuses
  // an in-flight initial fetch (no data, so no cancelRefetch); the old response then raised the answer count to 1 and
  // was certified for c2: "Verified zero" with no later block, reconnect or focus to correct it.
  const setup = () => {
    vi.useFakeTimers();
    // root.tsx's defaults: indexed answers never refetch on a timer; only retries are off for the test
    const client = new QueryClient({ defaultOptions: { queries: { ...QUERY_DEFAULTS.queries, retry: false } } });
    const rest = { cursor: "c1", balance: "0" }; // what /ready and the balance endpoint answer now
    const readyAt = (cursor: string): ReadyResponse => ({
      status: "ready",
      checks: { capabilities: "ok" },
      coverage: { cursor, history_capabilities: { current_funds: "indexed" } },
    });
    // every balance request: the cursor when it started and a gate holding its answer (read when it started)
    const requests: { cursor: string; release: () => void }[] = [];
    const balanceQuery = {
      queryKey: ["addresses", { address: "a" }],
      queryFn: async () => {
        const read = { balance: rest.balance };
        let release!: () => void;
        const gate = new Promise<void>((r) => (release = r));
        requests.push({ cursor: rest.cursor, release });
        await gate;
        return read;
      },
    };
    const refresher = createIndexRefresher(client, 1500);
    const ready = new QueryObserver(client, { ...READY_QUERY, queryFn: async () => readyAt(rest.cursor) });
    const unsubscribeReady = ready.subscribe((r) => refresher.onCursor(r.data?.coverage?.cursor));
    const balance = new QueryObserver(client, balanceQuery);
    // what the address page shows (useIndexState's `current`, addressdetails.tsx's label)
    const shown = () => {
      const r = ready.getCurrentResult().data;
      const checkpoint = client.getQueryData<IndexCheckpoint>(CHECKPOINT_KEY);
      const view = client.getQueryCache().find({ queryKey: balanceQuery.queryKey, exact: true });
      const data = balance.getCurrentResult().data;
      return {
        balance: data?.balance,
        label: data && balanceLabel("ready", r, BigInt(data.balance), atCheckpoint(checkpoint, r, view))?.kind,
      };
    };
    // the /ready poll moves to `cursor` (READY_QUERY.refetchInterval; query-core runs no interval timer here)
    const advance = async (cursor: string, balanceNow: string) => {
      rest.cursor = cursor;
      rest.balance = balanceNow;
      await vi.advanceTimersByTimeAsync(READY_QUERY.refetchInterval);
      await ready.refetch();
      await vi.advanceTimersByTimeAsync(0);
      expect(client.getQueryData<IndexCheckpoint>(CHECKPOINT_KEY)?.cursor).toBe(cursor);
    };
    const done = () => {
      refresher.cancel();
      unsubscribeReady();
      client.clear();
    };
    return { client, requests, balance, balanceQuery, shown, advance, done };
  };

  it("does not certify the initial answer read at c1 and refetches after c2", async () => {
    const { requests, balance, shown, advance, done } = setup();
    await vi.advanceTimersByTimeAsync(0); // /ready answers c1; nothing is cached for the address yet
    const unsubscribe = balance.subscribe(() => {}); // the address page opens
    await vi.advanceTimersByTimeAsync(0);
    expect(requests.map((r) => r.cursor)).toEqual(["c1"]);

    await advance("c2", "100000000"); // the payment is committed while the first request is in flight
    requests[0].release(); // the old answer (zero at c1) arrives
    await vi.advanceTimersByTimeAsync(0);
    expect(shown().label).not.toBe("verified_zero");
    expect(shown().balance).toBeUndefined(); // the c1 answer was discarded, not shown as current
    expect(requests.map((r) => r.cursor)).toEqual(["c1", "c2"]); // a new request started after c2

    requests[1].release();
    await vi.advanceTimersByTimeAsync(0);
    expect(shown()).toEqual({ balance: "100000000", label: undefined });
    unsubscribe();
    done();
  });

  it("certifies only a request started after the latest of overlapping cursor changes", async () => {
    const { requests, balance, shown, advance, done } = setup();
    await vi.advanceTimersByTimeAsync(0);
    const unsubscribe = balance.subscribe(() => {});
    await vi.advanceTimersByTimeAsync(0);

    await advance("c2", "0");
    await advance("c3", "100000000"); // c3 arrives while the request started for c2 is still in flight
    expect(requests.map((r) => r.cursor)).toEqual(["c1", "c2", "c3"]);
    requests[1].release(); // the c2 answer (zero) arrives after c3
    requests[0].release();
    await vi.advanceTimersByTimeAsync(0);
    expect(shown().label).not.toBe("verified_zero");
    expect(shown().balance).toBeUndefined();
    requests[2].release();
    await vi.advanceTimersByTimeAsync(0);
    expect(shown()).toEqual({ balance: "100000000", label: undefined });

    // with an answer cached: c4 and c5 overlap the same way, and the zero read at c4 is never certified for c5
    await advance("c4", "0");
    await advance("c5", "0");
    expect(requests.map((r) => r.cursor)).toEqual(["c1", "c2", "c3", "c4", "c5"]);
    requests[3].release();
    await vi.advanceTimersByTimeAsync(0);
    expect(shown()).toEqual({ balance: "100000000", label: "not_verified" });
    requests[4].release();
    await vi.advanceTimersByTimeAsync(0);
    expect(shown()).toEqual({ balance: "0", label: "verified_zero" });
    expect(requests).toHaveLength(5);
    unsubscribe();
    done();
  });

  it("does not certify an old request that was in flight while the page was closed", async () => {
    const { client, requests, balance, balanceQuery, shown, advance, done } = setup();
    await vi.advanceTimersByTimeAsync(0);
    const first = new QueryObserver(client, balanceQuery);
    const unsubscribeFirst = first.subscribe(() => {});
    await vi.advanceTimersByTimeAsync(0);
    unsubscribeFirst(); // the address page is left while its request reads c1; the request keeps running

    await advance("c2", "100000000"); // the view is inactive: invalidation does not refetch it
    const unsubscribe = balance.subscribe(() => {}); // the page is opened again after c2
    await vi.advanceTimersByTimeAsync(0);
    requests[0].release();
    await vi.advanceTimersByTimeAsync(0);
    expect(requests.map((r) => r.cursor)).toEqual(["c1", "c2"]);
    expect(shown().balance).toBeUndefined();
    requests[1].release();
    await vi.advanceTimersByTimeAsync(0);
    expect(shown()).toEqual({ balance: "100000000", label: undefined });
    unsubscribe();
    done();
  });
});

describe("an unchanged answer after a new cursor", () => {
  // Regression: at a new cursor the checkpoint hides the supply (and labels a balance "refreshing") until the view
  // answers again. When that answer equals the previous one, query-core keeps the same `data` reference, so the
  // Dashboard's observer (which tracks only `data`) was not notified and the current, unchanged supply stayed hidden
  // until an unrelated render. useIndexState now renders again on every indexed answer (onIndexedAnswer).
  it("is reported as an answer, and certifies the view, although a data-only observer is not notified", async () => {
    const client = new QueryClient({ defaultOptions: { queries: { ...QUERY_DEFAULTS.queries, retry: false } } });
    const refresher = createIndexRefresher(client, 1500);
    const supply = new QueryObserver(client, {
      queryKey: ["coinSupply"],
      queryFn: async () => ({ circulatingSompi: "500000000000" }),
      notifyOnChangeProps: ["data"], // what `const { data: supply } = useQuery(...)` tracks in Dashboard.tsx
    });
    let dataNotifications = 0;
    const unsubscribe = supply.subscribe(() => dataNotifications++);
    await supply.refetch();
    const first = supply.getCurrentResult().data;
    dataNotifications = 0;

    const answers: string[] = [];
    const stop = onIndexedAnswer(client, () => answers.push("answer"));
    const at = (cursor: string) => ({ status: "ready", checks: {}, coverage: { cursor } }) as ReadyResponse;
    const current = (cursor: string) =>
      atCheckpoint(
        client.getQueryData<IndexCheckpoint>(CHECKPOINT_KEY),
        at(cursor),
        client.getQueryCache().find({ queryKey: ["coinSupply"], exact: true }),
      );
    refresher.onCursor("c2"); // records the checkpoint and refetches the supply; the checkpoint itself is no answer
    expect(current("c2")).toBe(false);
    await vi.waitFor(() => expect(answers).toEqual(["answer"]));
    expect(current("c2")).toBe(true);
    expect(supply.getCurrentResult().data).toBe(first); // same reference: nothing a data-only observer sees changed
    expect(dataNotifications).toBe(0);

    stop();
    await supply.refetch();
    expect(answers).toEqual(["answer"]);
    refresher.cancel();
    unsubscribe();
    client.clear();
  });

  it("ignores /ready, the checkpoint and failed requests", async () => {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const answers: string[] = [];
    const stop = onIndexedAnswer(client, () => answers.push("answer"));
    await client.fetchQuery({ ...READY_QUERY, queryFn: async () => ready("ready", {}) });
    client.setQueryData<IndexCheckpoint>(CHECKPOINT_KEY, { cursor: "c1", answers: {} });
    await expect(
      client.fetchQuery({ queryKey: ["coinSupply"], queryFn: async () => Promise.reject(new Error("down")) }),
    ).rejects.toThrow("down");
    expect(answers).toEqual([]);
    await client.fetchQuery({ queryKey: ["addresses", { address: "a" }], queryFn: async () => ({ balance: "0" }) });
    expect(answers).toEqual(["answer"]);
    stop();
    client.clear();
  });
});

describe("an open tab whose API starts serving another chain", () => {
  it("reports the change once, and not for an outage or the same chain", () => {
    const change = vi.fn();
    const guard = createChainGuard(change);
    const from = (history_start_hash?: string) =>
      ({ status: "ready", checks: {}, coverage: { history_start_hash } }) as ReadyResponse;
    for (const ready of [undefined, from(), from("devnet"), from(), undefined, from("devnet")]) guard(ready);
    expect(change).not.toHaveBeenCalled();
    guard(from("testnet"));
    guard(from("testnet"));
    expect(change).toHaveBeenCalledTimes(1);
  });
});
