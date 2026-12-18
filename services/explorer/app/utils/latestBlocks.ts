type LiveRow = { hash: string; timestampMs: string; blueScore?: string; txCount?: number };
type IndexedRow = { hash: string; timestamp: string; blueScore: number; txCount: number };

/** Prefer live DAG rows, but keep indexed history visible when the DAG is unavailable. */
export function selectLatestBlocks(
  graph: readonly LiveRow[] | undefined,
  snapshot: readonly LiveRow[] | undefined,
  indexed: readonly IndexedRow[] | undefined,
): readonly LiveRow[] {
  return graph ?? snapshot ?? (indexed ?? []).map(block => ({
    hash: block.hash,
    timestampMs: String(block.timestamp),
    blueScore: String(block.blueScore),
    txCount: block.txCount,
  }));
}
