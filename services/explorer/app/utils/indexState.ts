import type { QueryClient, QueryKey } from "@tanstack/react-query";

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
  if (c.chain === "unverified" || c.index_progress === "incomplete_history") return "incomplete_history";
  if ((c.chain && c.chain !== "ok") || (c.node_chain && c.node_chain !== "ok")) return "unverified_chain";
  if (c.freshness === "stale" || c.freshness === "node_behind_index") return "stale";
  return "not_ready";
}

export const INDEX_STATE_TEXT: Record<Exclude<IndexState, "ready">, string> = {
  loading: "Checking the index state.",
  unavailable: "Indexer data is unavailable. Values shown may be missing or out of date.",
  wrong_chain: "The index belongs to a different chain than this explorer expects. Values are not shown as valid.",
  incomplete_history:
    "The index does not have complete acceptance history. Some blocks or transactions may be unavailable; displayed balances are not verified as complete.",
  unverified_chain: "The index's chain could not be verified. Values are not confirmed.",
  stale: "The index and the connected node are not at a consistent checkpoint. Recent transactions and balances may be missing.",
  not_ready: "The index is not ready yet. Values shown may be incomplete.",
};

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

/**
 * Socket hints to REST refetches. A block event, a (re)connect and the index becoming ready again after an outage
 * (API, database or node) only schedule one coalesced refetch of the indexed views; the event payload is ignored, so
 * duplicate, out-of-order or missed events cannot change what is shown, which is always the REST answer.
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
    cancel: () => coalescer.cancel(),
  };
}

export type BalanceLabel = { kind: "verified_zero" | "stale" | "not_verified"; text: string } | null;

/**
 * The label next to a displayed balance. A zero is "verified" only when the index is ready for the expected chain and
 * the API validated an explicit claim that the index derives current funds (checks.capabilities "ok" and
 * current_funds "indexed"). A missing, unvalidated or other claim never verifies a balance: a legacy index without the
 * claim, or a ready answer without it, is "not verified". A balance from a lagging index is "stale"; any other
 * not-ready state is "not verified". A ready, non-zero balance with a validated claim needs no label.
 */
export function balanceLabel(state: IndexState, ready: ReadyResponse | undefined, balance: bigint): BalanceLabel {
  if (state === "ready") {
    const funds = ready?.coverage?.history_capabilities?.current_funds;
    if (ready?.checks?.capabilities !== "ok" || funds !== "indexed") {
      const why =
        funds === undefined || ready?.checks?.capabilities !== "ok"
          ? "The index did not report a validated claim that it can derive current funds."
          : INDEX_STATE_TEXT.incomplete_history;
      return { kind: "not_verified", text: `Not verified: ${why}` };
    }
    return balance === 0n
      ? { kind: "verified_zero", text: "Verified zero: the index is complete and current for this chain." }
      : null;
  }
  if (state === "stale") return { kind: "stale", text: `Stale balance: ${INDEX_STATE_TEXT.stale}` };
  return { kind: "not_verified", text: `Not verified: ${INDEX_STATE_TEXT[state]}` };
}
