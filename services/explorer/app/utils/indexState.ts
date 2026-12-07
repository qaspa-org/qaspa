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
