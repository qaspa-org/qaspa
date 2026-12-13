export const DAG_WINDOW = 64;
export const DAG_PARENT_LIMIT = 64;
export const DAG_MAX_AGE_MS = 15_000;
export type DagBlock = { hash: string; daaScore: string; timestampMs: string; parents: readonly string[] };
export type DagSnapshot = {
  network: "qaspa-devnet";
  genesis: string;
  observedAt: string;
  indexedBlocks: string;
  countObservedAt: string;
  blocks: readonly DagBlock[];
};
export type DagSource = (signal: AbortSignal) => Promise<DagSnapshot>;
const hash = (v: unknown): v is string => typeof v === "string" && /^[a-f0-9]{64}$/.test(v);
const uint = (v: unknown): v is string =>
  typeof v === "string" && /^(0|[1-9][0-9]{0,19})$/.test(v) && BigInt(v) <= 18446744073709551615n;
const record = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
const instant = (v: unknown): v is string => typeof v === "string" && /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,9})?Z$/.test(v) && Number.isFinite(Date.parse(v));
export function parseDagSnapshot(value: unknown): DagSnapshot {
  if (!record(value) || value.network !== "qaspa-devnet" || !hash(value.genesis) ||
      !instant(value.observedAt) || !instant(value.countObservedAt) || !uint(value.indexedBlocks) ||
      !Array.isArray(value.blocks) || value.blocks.length === 0 || value.blocks.length > DAG_WINDOW || BigInt(value.indexedBlocks) < BigInt(value.blocks.length) ||
      Date.parse(value.countObservedAt) > Date.parse(value.observedAt)) throw new Error("Invalid DAG snapshot");
  const seen = new Set<string>();
  const blocks: DagBlock[] = value.blocks.map((b: unknown) => {
    if (!record(b) || !hash(b.hash) || seen.has(b.hash) || !uint(b.daaScore) || !uint(b.timestampMs) ||
        BigInt(b.timestampMs) > 8640000000000000n || !Array.isArray(b.parents) ||
        b.parents.length > DAG_PARENT_LIMIT || (b.hash !== value.genesis && b.parents.length === 0) ||
        !b.parents.every(hash) || b.parents.includes(b.hash) || new Set(b.parents).size !== b.parents.length)
      throw new Error("Invalid DAG block");
    seen.add(b.hash);
    return { hash: b.hash, daaScore: b.daaScore, timestampMs: b.timestampMs, parents: b.parents };
  });
  return { network: value.network, genesis: value.genesis, observedAt: value.observedAt,
    indexedBlocks: value.indexedBlocks, countObservedAt: value.countObservedAt, blocks };
}
export function formatUnsigned(value: string): string {
  return value.replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

// The browser must never keep presenting an expired observation as live while
// an outstanding request is slow. A small future-clock tolerance is explicit.
export function snapshotLifetime(snapshot: DagSnapshot, now: number): number {
  const age = now - Date.parse(snapshot.observedAt);
  if (!Number.isFinite(age) || age < -30_000) return 0;
  return Math.max(0, DAG_MAX_AGE_MS - Math.max(0, age));
}
