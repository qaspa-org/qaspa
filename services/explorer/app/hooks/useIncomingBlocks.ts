import { createBlockDeduper, mergeLiveBlock } from "../utils/liveBlocks";
import { useSocketRoom } from "./useSocketRoom";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

// The socket server sends each output as an object; amounts are sompi decimal strings (services/socket/sockets/blocks.py)
export interface BlockOutput {
  address: string | null;
  amount: string;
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
  stealthAmount?: string;
  totalAmount?: string;
  txs: {
    txId: string;
    /** The sum of all outputs, change included; null or missing when the node's data had no valid total. */
    outputTotalSompi?: string | null;
    /** At most the last 20 outputs: never sum them as the transaction's amount. */
    outputs: BlockOutput[];
  }[];
}

export const useIncomingBlocks = () => {
  const [blocks, setBlocks] = useState<Block[]>([]);
  const [newBlockHashes, setNewBlockHashes] = useState<Set<string>>(new Set());

  const startTimeRef = useRef(Date.now());
  const [blockCount, setBlockCount] = useState(0);
  const [blocksPerSecond, setBlocksPerSecond] = useState(0);
  const lastThrottleTime = useRef(0);

  const seen = useRef(createBlockDeduper());

  const handleBlocks = useCallback((newBlock: Block) => {
    if (!seen.current.accept(newBlock.block_hash)) return; // a duplicate event is counted and listed once
    setBlockCount((prevBlockCount) => prevBlockCount + 1);
    setBlocks((prevBlocks) => mergeLiveBlock(prevBlocks, newBlock, 20));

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
