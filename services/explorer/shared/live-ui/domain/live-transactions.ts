import type { ActivityTransaction } from "./snapshot";

const MAX_PENDING = 8;
const MAX_AGE_MS = 30_000;
const hash = (value: unknown): value is string => typeof value === "string" && /^[a-f0-9]{64}$/.test(value);

/** IDs observed in verified node blocks are provisional until indexed. */
export class LiveTransactions {
  private pending = new Map<string, { row: ActivityTransaction; until: number }>();

  observe(event: unknown, now: number): void {
    if (typeof event !== "object" || event === null || !("dag" in event) || !("txs" in event)) return;
    const { dag, txs } = event;
    if (typeof dag !== "object" || dag === null || !("timestampMs" in dag) ||
        typeof dag.timestampMs !== "string" || !/^\d{1,16}$/.test(dag.timestampMs) ||
        BigInt(dag.timestampMs) > 8640000000000000n || !Array.isArray(txs)) return;
    for (const tx of txs.slice(-20)) {
      if (typeof tx !== "object" || tx === null || !("txId" in tx) || !hash(tx.txId)) continue;
      if (!this.pending.has(tx.txId)) {
        this.pending.set(tx.txId, { row: { id: tx.txId, kind: "unknown", outputTotalSompi: null,
          accepted: null, timestampMs: dag.timestampMs }, until: now + MAX_AGE_MS });
      }
    }
    while (this.pending.size > MAX_PENDING) this.pending.delete(this.pending.keys().next().value!);
  }

  reconcile(indexed: readonly ActivityTransaction[] | undefined, now: number): ActivityTransaction[] {
    const ids = new Set(indexed?.map(row => row.id));
    for (const [id, entry] of this.pending) if (ids.has(id) || entry.until <= now) this.pending.delete(id);
    return [...Array.from(this.pending.values(), entry => entry.row).reverse(), ...(indexed ?? [])].slice(0, MAX_PENDING);
  }

  reset(): void { this.pending.clear(); }
}
