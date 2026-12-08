import { useSocketRoom } from "./useSocketRoom";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

// WebSocket sends outputs as [address, amount] tuples
export type BlockOutputTuple = [string, string];

export interface BlockOutput {
  address: string | null;
  amount: number | string;
  isStealth?: boolean;
}

export interface Block {
  block_hash: string;
  difficulty: number;
  blueScore: string;
  daaScore?: string | number;
  timestamp: string;
  txCount: number;
  isChainBlock?: boolean;
  stealthOutputCount?: number;
  stealthAmount?: number;
  totalAmount?: number;
  txs: {
    txId: string;
    outputs: BlockOutputTuple[];
  }[];
}

// Helper to get amount from output tuple
export const getOutputAmount = (output: BlockOutputTuple): number => {
  return Number(output[1]) || 0;
};

export const useIncomingBlocks = () => {
  const [blocks, setBlocks] = useState<Block[]>([]);
  const [newBlockHashes, setNewBlockHashes] = useState<Set<string>>(new Set());

  const startTimeRef = useRef(Date.now());
  const [blockCount, setBlockCount] = useState(0);
  const [blocksPerSecond, setBlocksPerSecond] = useState(0);
  const lastThrottleTime = useRef(0);

  const handleBlocks = useCallback((newBlock: Block) => {
    setBlockCount((prevBlockCount) => prevBlockCount + 1);
    setBlocks((prevBlocks) => [newBlock, ...prevBlocks.slice(0, 19)]);

    // Track new block for highlight animation
    setNewBlockHashes((prev) => new Set([...prev, newBlock.block_hash]));

    // Remove from new set after animation duration (2.5s)
    setTimeout(() => {
      setNewBlockHashes((prev) => {
        const next = new Set(prev);
        next.delete(newBlock.block_hash);
        return next;
      });
    }, 2500);
  }, []);

  useSocketRoom<Block>({
    room: "blocks",
    eventName: "new-block",
    onMessage: handleBlocks,
  });

  useEffect(() => {
    // Reset start time when first block arrives
    if (blockCount === 1) {
      startTimeRef.current = Date.now();
    }
  }, [blockCount]);

  useEffect(() => {
    // Throttle updates to avoid excessive re-renders
    const now = Date.now();
    if (now - lastThrottleTime.current >= 200 && blockCount > 0) {
      const elapsedSeconds = Math.max((now - startTimeRef.current) / 1000, 0.5);
      setBlocksPerSecond(blockCount / elapsedSeconds);
      lastThrottleTime.current = now;
    }
  }, [blockCount]);

  const txs = [];

  for (const block of blocks) {
    for (const tx of block.txs) {
      txs.push(tx);
      if (txs.length > 20) break;
    }
    if (txs.length > 20) break;
  }

  return {
    blocks,
    blocksPerSecond,
    transactions: txs,
    newBlockHashes,
  };
};
