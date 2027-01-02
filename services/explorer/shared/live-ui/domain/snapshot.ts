export const DAG_WINDOW = 64;
export const DAG_PARENT_LIMIT = 64;
export const DAG_MAX_AGE_MS = 15_000;
export type DagBlock = { hash: string; daaScore: string; timestampMs: string; parents: readonly string[]; blueScore?: string; txCount?: number };
export type ActivityTransaction = { id: string; kind: "mining_reward" | "transaction" | "pq_payment" | "unknown"; outputTotalSompi: string | null; accepted: boolean | null; timestampMs: string };
export type DagSnapshot = {
  network: "qaspa-devnet" | "qaspa-testnet-2" | "qaspa-testnet-3";
  genesis: string;
  observedAt: string;
  indexedBlocks: string;
  countObservedAt: string;
  blocks: readonly DagBlock[];
  indexedBps?: number;
  hashrateHps?: string;
  indexedSupplySompi?: string;
  /** Time of the hashrate, and of the supply when the source has no supplyObservedAt */
  metricsObservedAt?: string;
  supplyObservedAt?: string;
  transactions?: readonly ActivityTransaction[];
};
export type DagGraph = Pick<DagSnapshot,"genesis"|"blocks">;
export type DagSource = (signal: AbortSignal) => Promise<DagSnapshot>;
const hash = (v: unknown): v is string => typeof v === "string" && /^[a-f0-9]{64}$/.test(v);
const uint = (v: unknown): v is string =>
  typeof v === "string" && /^(0|[1-9][0-9]{0,19})$/.test(v) && BigInt(v) <= 18446744073709551615n;
const record = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
const instant = (v: unknown): v is string => typeof v === "string" && /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,9})?Z$/.test(v) && Number.isFinite(Date.parse(v));
// KGI's original height rule is max(parent heights) + 1. Only parents
// present in this bounded snapshot contribute; this is not a chain height.
export function windowHeights(blocks: readonly DagBlock[]): Map<string, number> {
  const byHash = new Map(blocks.map(block => [block.hash, block]));
  const heights = new Map<string, number>();
  const visiting = new Set<string>();
  function height(hash: string): number {
    const known = heights.get(hash);
    if (known !== undefined) return known;
    if (visiting.has(hash)) throw new Error("Cyclic DAG snapshot");
    visiting.add(hash);
    let rank = 0;
    for (const parent of byHash.get(hash)!.parents) {
      if (byHash.has(parent)) rank = Math.max(rank, height(parent) + 1);
    }
    visiting.delete(hash);
    heights.set(hash, rank);
    return rank;
  }
  for (const block of blocks) height(block.hash);
  return heights;
}

export function parseDagBlock(b: unknown, genesis: string): DagBlock {
  if (!record(b) || !hash(b.hash) || !uint(b.daaScore) || !uint(b.timestampMs) ||
      BigInt(b.timestampMs) > 8640000000000000n || !Array.isArray(b.parents) ||
      b.parents.length > DAG_PARENT_LIMIT || (b.hash !== genesis && b.parents.length === 0) ||
      !b.parents.every(hash) || b.parents.includes(b.hash) || new Set(b.parents).size !== b.parents.length)
    throw new Error("Invalid DAG block");
  return {hash:b.hash,daaScore:b.daaScore,timestampMs:b.timestampMs,parents:b.parents};
}

export function parseDagSnapshot(value: unknown): DagSnapshot {
  if (!record(value) || (value.network !== "qaspa-devnet" && value.network !== "qaspa-testnet-2" && value.network !== "qaspa-testnet-3") || !hash(value.genesis) ||
      !instant(value.observedAt) || !instant(value.countObservedAt) || !uint(value.indexedBlocks) ||
      !Array.isArray(value.blocks) || value.blocks.length === 0 || value.blocks.length > DAG_WINDOW || BigInt(value.indexedBlocks) < BigInt(value.blocks.length) ||
      Date.parse(value.countObservedAt) > Date.parse(value.observedAt)) throw new Error("Invalid DAG snapshot");
  const seen = new Set<string>();
  const blocks: DagBlock[] = value.blocks.map((b: unknown) => {
    const block=parseDagBlock(b,value.genesis as string);
    if(seen.has(block.hash))throw new Error("Duplicate DAG block");
    seen.add(block.hash);
    return block;
  });
  windowHeights(blocks);
  const {indexedBps, hashrateHps, indexedSupplySompi, metricsObservedAt, supplyObservedAt} = value;
  if ((indexedBps !== undefined && (typeof indexedBps !== "number" || !Number.isFinite(indexedBps) || indexedBps < 0)) ||
      (hashrateHps !== undefined && !uint(hashrateHps)) ||
      (indexedSupplySompi !== undefined && !uint(indexedSupplySompi)) ||
      (metricsObservedAt !== undefined && (!instant(metricsObservedAt) || Date.parse(metricsObservedAt) > Date.parse(value.observedAt))) ||
      (supplyObservedAt !== undefined && (!instant(supplyObservedAt) || Date.parse(supplyObservedAt) > Date.parse(value.observedAt))) ||
      ((hashrateHps !== undefined || indexedSupplySompi !== undefined) && metricsObservedAt === undefined))
    throw new Error("Invalid live metrics");
  let transactions: ActivityTransaction[] | undefined;
  if (value.transactions !== undefined) {
    if (!Array.isArray(value.transactions) || value.transactions.length > 8) throw new Error("Invalid activity feed");
    const ids = new Set<string>();
    transactions = value.transactions.map((t: unknown) => {
      if (!record(t) || !hash(t.id) || ids.has(t.id) ||
          (t.kind !== "mining_reward" && t.kind !== "transaction" && t.kind !== "pq_payment" && t.kind !== "unknown") ||
          (t.outputTotalSompi !== null && !uint(t.outputTotalSompi)) || typeof t.accepted !== "boolean" ||
          !uint(t.timestampMs) || BigInt(t.timestampMs) > 8640000000000000n)
        throw new Error("Invalid activity transaction");
      ids.add(t.id);
      return {id:t.id, kind:t.kind, outputTotalSompi:t.outputTotalSompi, accepted:t.accepted, timestampMs:t.timestampMs};
    });
  }
  return { network: value.network, genesis: value.genesis, observedAt: value.observedAt,
    indexedBlocks: value.indexedBlocks, countObservedAt: value.countObservedAt, blocks,
    indexedBps: indexedBps as number | undefined, hashrateHps: hashrateHps as string | undefined,
    indexedSupplySompi: indexedSupplySompi as string | undefined, metricsObservedAt: metricsObservedAt as string | undefined,
    supplyObservedAt: (supplyObservedAt ?? (indexedSupplySompi === undefined ? undefined : metricsObservedAt)) as string | undefined, transactions };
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

/** Render exact sompi without floating-point interpolation. */
export function formatIndexedSupply(value: string): string {
  const n = BigInt(value), whole = n / 100000000n;
  const fraction = (n % 100000000n).toString().padStart(8, "0").replace(/0+$/, "");
  return formatUnsigned(whole.toString()) + (fraction ? "." + fraction : "") + " QASPA";
}
export function formatHashrate(value: string): string {
  const n = BigInt(value);
  for (const [unit, scale] of [["EH/s", 10n**18n], ["PH/s", 10n**15n], ["TH/s", 10n**12n], ["GH/s", 10n**9n], ["MH/s", 10n**6n], ["kH/s", 1000n]] as const) {
    if (n >= scale) {
      const hundredths = n * 100n / scale;
      return (hundredths / 100n).toString() + "." + (hundredths % 100n).toString().padStart(2, "0") + " " + unit;
    }
  }
  return value + " H/s";
}

const NETWORK_LABELS: Record<string, string> = {
  "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8": "Devnet",
  "9e08ec30413cac116da00cce1d4eacc1c2fb27f8273efc64a1d0b887ee0646c0": "Testnet",
};
/** The network of the chain that is shown, by its genesis; nothing for an unknown one. */
export const networkLabel = (genesis: string | undefined): string | undefined => genesis ? NETWORK_LABELS[genesis] : undefined;
