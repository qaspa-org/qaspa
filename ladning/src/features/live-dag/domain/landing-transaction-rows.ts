import type { ActivityTransaction } from "../../../../shared/live-ui/domain/snapshot";

const isPayment = (row: ActivityTransaction) => row.kind === "transaction" || row.kind === "pq_payment";

export function landingTransactionRows(
  live: readonly ActivityTransaction[] | undefined,
  indexed: readonly ActivityTransaction[] | undefined,
): ActivityTransaction[] | undefined {
  if (!live && !indexed) return undefined;
  const rows = live ?? indexed ?? [];
  const payments = new Map<string, ActivityTransaction>();
  for (const row of [...rows, ...(indexed ?? [])]) {
    if (isPayment(row)) payments.set(row.id, row);
  }
  const pinned = [...payments.values()]
    .sort((a, b) => Number(b.timestampMs) - Number(a.timestampMs) || b.id.localeCompare(a.id))
    .slice(0, 2);
  const pinnedIds = new Set(pinned.map(row => row.id));
  return [...pinned, ...rows.filter(row => !pinnedIds.has(row.id))].slice(0, 7);
}
