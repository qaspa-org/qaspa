import { socket } from "../api/socket";
import { createRateMeter, type BlockRate } from "../utils/blockRate";
import { createBlockDeduper, mergeLiveBlock } from "../utils/liveBlocks";
import { useSocketRoom } from "./useSocketRoom";
import { useCallback, useEffect, useRef, useState } from "react";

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

  const meter = useRef(createRateMeter());
  const [blockRate, setBlockRate] = useState<BlockRate>({ kind: "unavailable" });

  const seen = useRef(createBlockDeduper());

  const handleBlocks = useCallback((newBlock: Block) => {
    if (!seen.current.accept(newBlock.block_hash)) return; // a duplicate event is counted and listed once
    meter.current.block(Date.now());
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

  // Blocks from before a lost connection say nothing about the network behind the new one: the list starts again. This
  // runs on the socket's own event, before the first block of the new connection.
  useEffect(() => {
    const restart = () => {
      seen.current = createBlockDeduper();
      setBlocks([]);
    };
    socket.on("connect", restart);
    return () => void socket.off("connect", restart);
  }, []);

  const { connected } = useSocketRoom<Block>({
    room: "blocks",
    eventName: "new-block",
    onMessage: handleBlocks,
  });

  useEffect(() => {
    if (connected) meter.current.connected(Date.now());
    else meter.current.disconnected();
    const update = () => setBlockRate(meter.current.read(Date.now()));
    update();
    // on a timer, not on blocks: the rate must also fall when blocks stop
    const timer = setInterval(update, 1000);
    return () => clearInterval(timer);
  }, [connected]);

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
    blockRate,
    transactions: txs,
    newBlockHashes,
  };
};
