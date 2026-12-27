import type { Query, QueryClient, QueryKey } from "@tanstack/react-query";

/**
 * Index state for the UI, from GET /ready (services/api/cmd/api/ready.go). A shown balance is only "verified" when
 * the API says the index is ready for the expected chain; otherwise the UI says why it may be wrong or old.
 */
export interface ReadyResponse {
  status: "ready" | "not_ready";
  checks: Record<string, string>;
  coverage: {
    history_start_hash?: string;
    history_from_genesis?: boolean;
    cursor?: string;
    cursor_daa_score?: number;
    node_virtual_daa_score?: number;
    network_name?: string;
    incomplete_reason?: string;
    /** The indexer's per-capability claim (G7.4), present only when the API validated it (checks.capabilities). */
    history_capabilities?: {
      accepted_transactions?: string;
      address_history?: string;
      current_funds?: string;
      full_history_to_checkpoint?: boolean;
    };
    /** Per coverage view: "complete" or the reason it is not. */
    views?: Record<string, string>;
  };
}

export type IndexState =
  | "loading"
  | "ready"
  | "unavailable" // API or database unreachable
  | "wrong_chain"
  | "node_unavailable" // the node is unreachable: indexing is paused at the cursor, the indexed history is intact
  | "incomplete_history" // the index starts after genesis (pruned source): older history is missing
  | "unverified_chain"
  | "stale"
  | "not_ready";

export function indexState(ready: ReadyResponse | undefined, failed: boolean): IndexState {
  if (failed) return "unavailable";
  if (!ready) return "loading";
  if (ready.status === "ready") return "ready";
  const c = ready.checks ?? {};
  if (c.database === "unavailable") return "unavailable";
  if (c.chain === "wrong_chain") return "wrong_chain";
  if (nodeUnavailable(ready)) return "node_unavailable";
  if (c.chain === "unverified" || c.index_progress === "incomplete_history") return "incomplete_history";
  if ((c.chain && c.chain !== "ok") || (c.node_chain && c.node_chain !== "ok")) return "unverified_chain";
  if (c.freshness === "stale" || c.freshness === "node_behind_index") return "stale";
  return "not_ready";
}

/**
 * The node is down and nothing else is wrong: the indexer lost its only source (SourceFollower records the acceptance
 * gap "source_unavailable" until a verified node is back), or the API cannot reach the node (node_chain unverified,
 * freshness unknown) while the index itself is complete. Any other failure keeps its own state: a wrong or unverified
 * chain, a real coverage gap (pruned start, lagging or wrong-chain source), malformed or inconsistent claims, an
 * outdated schema or an index that has not started.
 */
function nodeUnavailable(ready: ReadyResponse): boolean {
  const c = ready.checks ?? {};
  if (c.chain !== "ok" || (c.schema && c.schema !== "ok") || c.coverage) return false;
  if (c.capabilities && c.capabilities !== "ok" && c.capabilities !== "incomplete") return false;
  const gaps = (ready.coverage?.incomplete_reason ?? "").split(",").filter(Boolean);
  if (gaps.length > 0)
    return c.index_progress === "incomplete_history" && gaps.every((g) => g === "source_unavailable");
  return c.index_progress === "ok" && c.node_chain === "unverified" && c.freshness === "unknown";
}

export const INDEX_STATE_TEXT: Record<Exclude<IndexState, "ready">, string> = {
  loading: "Checking the index state.",
  unavailable: "Indexer data is unavailable. Values shown may be missing or out of date.",
  wrong_chain: "The index belongs to a different chain than this explorer expects. Values are not shown as valid.",
  node_unavailable:
    "Node unavailable — indexing is paused. Showing data indexed so far; it resumes automatically when the node returns.",
  incomplete_history:
    "The index does not have complete acceptance history. Some blocks or transactions may be unavailable; displayed balances are not verified as complete.",
  unverified_chain: "The index's chain could not be verified. Values are not confirmed.",
  stale: "The index and the connected node are not at a consistent checkpoint. Recent transactions and balances may be missing.",
  not_ready: "The index is not ready yet. Values shown may be incomplete.",
};

/** The text for a not-ready state, with the indexed DAA score when the node is down and /ready reports the cursor. */
export function indexStateText(state: Exclude<IndexState, "ready">, ready: ReadyResponse | undefined): string {
  const daa = ready?.coverage?.cursor_daa_score;
  if (state === "node_unavailable" && typeof daa === "number")
    return (
      `Node unavailable — indexing is paused. Showing data indexed up to DAA ${daa}; ` +
      "it resumes automatically when the node returns."
    );
  return INDEX_STATE_TEXT[state];
}

/**
 * Coalesces refresh hints: the first hint schedules one run after `delayMs`; hints before it runs are absorbed.
 */
export function createRefreshCoalescer(run: () => void, delayMs: number) {
  let timer: ReturnType<typeof setTimeout> | null = null;
  return {
    hint() {
      if (timer !== null) return;
      timer = setTimeout(() => {
        timer = null;
        run();
      }, delayMs);
    },
    cancel() {
      if (timer !== null) clearTimeout(timer);
      timer = null;
    },
  };
}

// Query keys holding indexed (PostgreSQL) state. Socket events are only hints to refetch these; they are never used as
// balances or history themselves.
const INDEXED_KEYS = new Set([
  "addresses",
  "utxos",
  "txCount",
  "transaction",
  "transactions",
  "transactionsCount",
  "block",
  "blocks",
  "topAddresses",
  "addressDistribution",
  "coinSupply",
  "ready",
]);

// The Explorer's QueryClient defaults (root.tsx): an indexed answer is never refetched on a timer, only on a socket
// hint, a (re)connect, window focus or a reload, so every indexed query must be in INDEXED_KEYS.
export const QUERY_DEFAULTS = {
  queries: {
    refetchOnWindowFocus: "always",
    staleTime: Infinity,
  },
} as const;

export const isIndexedQuery = (queryKey: QueryKey) => INDEXED_KEYS.has(String(queryKey[0]));

/** GET /ready, polled: the only indexed answer refreshed on a timer (useIndexState). */
export const READY_QUERY = { queryKey: ["ready"], refetchInterval: 15_000, staleTime: 0, retry: 1 } as const;

/**
 * The /ready cursor last seen, and how many answers each cached indexed view had had when it was seen. /ready is polled
 * on its own timer, so it can report a newer cursor (or turn ready) after the last refetch of a monetary view: a view
 * counts as current for the cursor only once it has answered again since (atCheckpoint).
 */
export const CHECKPOINT_KEY = ["indexCheckpoint"] as const;
export interface IndexCheckpoint {
  cursor: string;
  answers: Record<string, number>;
}

const refreshedView = (q: Query) => isIndexedQuery(q.queryKey) && q.queryKey[0] !== "ready";

/**
 * Calls `onAnswer` after every successful answer of an indexed view, including one equal to the previous answer.
 * atCheckpoint reads the answer count, which a component does not subscribe to: a refetch with an unchanged JSON
 * answer keeps the same `data` reference (structural sharing), so an observer that tracks only `data` is not notified,
 * and a view hidden or labelled "refreshing" at the checkpoint would stay so until an unrelated render.
 * Returns the unsubscribe function.
 */
export function onIndexedAnswer(queryClient: QueryClient, onAnswer: () => void): () => void {
  return queryClient.getQueryCache().subscribe((event) => {
    if (event.type === "updated" && event.action.type === "success" && refreshedView(event.query)) onAnswer();
  });
}

/** Is this cached view's answer from after /ready reported its current cursor? */
export function atCheckpoint(
  checkpoint: IndexCheckpoint | null | undefined,
  ready: ReadyResponse | undefined,
  view: Pick<Query, "queryHash" | "state"> | undefined,
): boolean {
  const cursor = ready?.coverage?.cursor;
  return (
    !!cursor &&
    !!view &&
    checkpoint?.cursor === cursor &&
    view.state.dataUpdateCount > (checkpoint.answers[view.queryHash] ?? 0)
  );
}

/**
 * Socket hints to REST refetches. A block event, a (re)connect and the index becoming ready again after an outage
 * (API, database or node) only schedule one coalesced refetch of the indexed views; the event payload is ignored, so
 * duplicate, out-of-order or missed events cannot change what is shown, which is always the REST answer.
 * A new /ready cursor (onCursor) cancels the indexed requests still in flight, records the checkpoint and refetches the
 * indexed views at once: the index can commit after the last block hint was handled (a quiet chain sends no later one),
 * and only /ready sees that commit. So a view is certified for the cursor only by a request started after it.
 */
export function createIndexRefresher(queryClient: QueryClient, delayMs = 1500) {
  const coalescer = createRefreshCoalescer(() => {
    void queryClient.invalidateQueries({ predicate: (q) => isIndexedQuery(q.queryKey) });
  }, delayMs);
  let shown: IndexState = "loading";
  return {
    onBlockEvent: () => coalescer.hint(),
    onConnect: () => coalescer.hint(),
    // views that failed or went stale while the index was not ready are fetched again once it is
    onIndexState: (state: IndexState) => {
      if (state === "ready" && shown !== "ready" && shown !== "loading") coalescer.hint();
      shown = state;
    },
    onCursor: (cursor: string | undefined) => {
      if (!cursor || queryClient.getQueryData<IndexCheckpoint>(CHECKPOINT_KEY)?.cursor === cursor) return;
      // A request already in flight may have read the index before this cursor. Cancel it (its answer is dropped and
      // the view reverts to what it had), so only a request started after the checkpoint can raise the answer count.
      // Invalidation alone would not: query-core reuses an in-flight first load (no data, so no cancelRefetch), and an
      // inactive view's in-flight request would be reused when its page is opened again.
      void queryClient.cancelQueries({ predicate: (q) => refreshedView(q) && q.state.fetchStatus !== "idle" });
      const views = queryClient.getQueryCache().findAll({ predicate: refreshedView });
      const answers = Object.fromEntries(views.map((q) => [q.queryHash, q.state.dataUpdateCount]));
      queryClient.setQueryData<IndexCheckpoint>(CHECKPOINT_KEY, { cursor, answers });
      void queryClient.invalidateQueries({ predicate: refreshedView });
    },
    cancel: () => coalescer.cancel(),
  };
}

/**
 * Calls `onChange` when /ready reports an index that starts at another block than before: an open tab is now served
 * from a different chain (Devnet replaced by Testnet). An answer without a start, as during an outage, changes nothing.
 */
export function createChainGuard(onChange: () => void) {
  let start: string | undefined;
  return (ready: ReadyResponse | undefined) => {
    const next = ready?.coverage?.history_start_hash;
    if (!next || next === start) return;
    const changed = start !== undefined;
    start = next;
    if (changed) onChange();
  };
}

export type BalanceLabel = { kind: "verified_zero" | "stale" | "not_verified"; text: string } | null;

export const REFRESHING_TEXT = "Refreshing to the index's current checkpoint.";

/**
 * The label next to a displayed balance. A zero is "verified" only when the index is ready for the expected chain,
 * the API validated an explicit claim that the index derives current funds (checks.capabilities "ok" and
 * current_funds "indexed"), and the balance was answered after /ready reported its current cursor (`current`, see
 * atCheckpoint). A missing, unvalidated or other claim never verifies a balance: a legacy index without the claim, or
 * a ready answer without it, is "not verified", and so is an answer older than the cursor until it is refetched.
 * A balance from a lagging index is "stale"; any other not-ready state is "not verified". A ready, current, non-zero
 * balance with a validated claim needs no label.
 */
export function balanceLabel(
  state: IndexState,
  ready: ReadyResponse | undefined,
  balance: bigint,
  current: boolean,
): BalanceLabel {
  if (state === "ready") {
    const funds = ready?.coverage?.history_capabilities?.current_funds;
    if (ready?.checks?.capabilities !== "ok" || funds !== "indexed") {
      const why =
        funds === undefined || ready?.checks?.capabilities !== "ok"
          ? "The index did not report a validated claim that it can derive current funds."
          : INDEX_STATE_TEXT.incomplete_history;
      return { kind: "not_verified", text: `Not verified: ${why}` };
    }
    if (!current) return { kind: "not_verified", text: `Not verified: ${REFRESHING_TEXT}` };
    return balance === 0n
      ? { kind: "verified_zero", text: "Verified zero: the index is complete and current for this chain." }
      : null;
  }
  if (state === "stale") return { kind: "stale", text: `Stale balance: ${INDEX_STATE_TEXT.stale}` };
  return { kind: "not_verified", text: `Not verified: ${indexStateText(state, ready)}` };
}
