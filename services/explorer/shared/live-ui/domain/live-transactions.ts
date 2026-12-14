import type { ActivityTransaction } from "./snapshot";

const MAX_PENDING = 8;
const newestFirst = (a: ActivityTransaction, b: ActivityTransaction): number => {
  const diff = BigInt(b.timestampMs) - BigInt(a.timestampMs);
  return diff > 0n ? 1 : diff < 0n ? -1 : a.id < b.id ? 1 : a.id > b.id ? -1 : 0;
};
const hash = (value: unknown): value is string => typeof value === "string" && /^[a-f0-9]{64}$/.test(value);

/** IDs observed in verified node blocks are provisional until indexed. */
export class LiveTransactions {
  private pending = new Map<string, ActivityTransaction>();
  private indexedRows = new Map<string, ActivityTransaction>();

  observe(event: unknown, _now: number): void {
    if (typeof event !== "object" || event === null || !("dag" in event) || !("txs" in event)) return;
    const { dag, txs } = event;
    if (typeof dag !== "object" || dag === null || !("timestampMs" in dag) ||
        typeof dag.timestampMs !== "string" || !/^\d{1,16}$/.test(dag.timestampMs) ||
        BigInt(dag.timestampMs) > 8640000000000000n || !Array.isArray(txs)) return;
    for (const tx of txs.slice(-20)) {
      if (typeof tx !== "object" || tx === null || !("txId" in tx) || !hash(tx.txId)) continue;
      if (!this.pending.has(tx.txId)) {
        const kind = "kind" in tx && (tx.kind === "mining_reward" || tx.kind === "transaction") ? tx.kind : "unknown";
        const amount = "outputTotalSompi" in tx && typeof tx.outputTotalSompi === "string" && /^(0|[1-9][0-9]{0,19})$/.test(tx.outputTotalSompi) && BigInt(tx.outputTotalSompi) <= 18446744073709551615n ? tx.outputTotalSompi : null;
        this.pending.set(tx.txId, { id: tx.txId, kind, outputTotalSompi: amount,
          accepted: null, timestampMs: dag.timestampMs });
      }
    }
    if (this.pending.size > MAX_PENDING) this.pending = new Map([...this.pending.values()].sort(newestFirst).slice(0, MAX_PENDING).reverse().map(row => [row.id, row]));
  }

  reconcile(indexed: readonly ActivityTransaction[] | undefined, _now: number): ActivityTransaction[] {
    // Keep the last observed rows across short index windows and reconnects.
    // Indexed entries replace provisional details without changing row identity.
    // Acceptance may change after a reorganisation. Once a row leaves the
    // current index sample, retain its details but do not assert its status.
    if (indexed !== undefined) {
      const current = new Set(indexed.map(row => row.id));
      for (const [id, row] of this.pending) if (row.accepted !== null && !current.has(id)) this.pending.set(id, {...row, accepted:null});
      for (const [id, row] of this.indexedRows) if (row.accepted !== null && !current.has(id)) this.indexedRows.set(id, {...row, accepted:null});
    }
    for (const row of indexed ?? []) {
      this.pending.set(row.id, row);
      this.indexedRows.set(row.id, row);
    }
    const recentIndexed = [...this.indexedRows.values()].sort(newestFirst).slice(0, MAX_PENDING);
    this.indexedRows = new Map(recentIndexed.map(row => [row.id, row]));
    const rows = [...this.pending.values()].sort(newestFirst).slice(0, MAX_PENDING);
    this.pending = new Map([...rows].reverse().map(row => [row.id, row]));
    return rows;
  }

  indexed(): ActivityTransaction[] { return [...this.indexedRows.values()]; }

  reset(): void { this.pending.clear(); this.indexedRows.clear(); }
}
