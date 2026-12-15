/**
 * Live block events from the socket server can arrive twice (reconnect, two rooms) or out of order. The live views
 * count and list each block once and keep the list in blue score order.
 */
export interface LiveBlock {
  block_hash: string;
  blueScore: string | number;
}

/** Remembers the last `limit` block hashes; accept() is true only the first time a hash is seen. */
export function createBlockDeduper(limit = 1000) {
  const seen = new Set<string>();
  return {
    accept(hash: string) {
      if (seen.has(hash)) return false;
      seen.add(hash);
      if (seen.size > limit) seen.delete(seen.values().next().value as string);
      return true;
    },
  };
}

const score = (b: LiveBlock) => {
  try {
    return BigInt(b.blueScore);
  } catch {
    return -1n; // a malformed score sorts last instead of breaking the live view
  }
};

/** Inserts a block by descending blue score (newest first), ignoring a hash already listed; keeps at most `max`. */
export function mergeLiveBlock<T extends LiveBlock>(blocks: T[], block: T, max: number): T[] {
  if (blocks.some((b) => b.block_hash === block.block_hash)) return blocks;
  const at = blocks.findIndex((b) => score(b) < score(block));
  const next = at === -1 ? [...blocks, block] : [...blocks.slice(0, at), block, ...blocks.slice(at)];
  return next.slice(0, max);
}
