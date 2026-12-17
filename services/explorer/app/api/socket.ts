import { config } from "../config";
import { useEffect, useState } from "react";
import { io } from "socket.io-client";

// Event types
export interface BlockAddedEvent {
  block_hash: string;
  daaScore: number | string;
  blueScore: number | string;
  timestamp: number | string;
  txCount: number;
  isChainBlock: boolean;
  difficulty: number;
  stealthOutputCount: number;
  stealthAmount: string; // sompi decimal strings
  totalAmount: string;
  txs: Array<{
    txId: string;
    outputs: Array<{
      address: string | null;
      amount: string;
      isStealth: boolean;
    }>;
  }>;
}

export interface VirtualChainChangedEvent {
  removedChainBlockHashes: string[];
  addedChainBlockHashes: string[];
  acceptedTransactionIds: string[];
}

export interface StealthStatsEvent {
  periodStartDaa: number;
  totalStealthOutputs: number;
  totalStealthAmount: string;
  blockCount: number;
}

// Socket instance with exponential backoff for reconnection. It never gives up: after a socket server restart or an
// outage longer than ten attempts (about a minute) the open page must reconnect by itself, without a reload.
export const socket = io(config.api.socketUrl, {
  path: "/ws/socket.io",
  autoConnect: true,
  transports: ["websocket", "polling"],
  reconnection: true,
  reconnectionAttempts: Infinity,
  reconnectionDelay: 1000,
  reconnectionDelayMax: 10000,
  randomizationFactor: 0.5,
});

// Room types
export type SocketRoom = "blocks" | "stealth" | "coinsupply" | "blockdag" | "bluescore" | "mempool";

// Room management
export function joinRoom(room: SocketRoom): void {
  socket.emit("join-room", room);
}

export function leaveRoom(room: SocketRoom): void {
  socket.emit("leave-room", room);
}

// Event subscriptions
export function onNewBlock(callback: (event: BlockAddedEvent) => void): () => void {
  socket.on("new-block", callback);
  return () => socket.off("new-block", callback);
}

export function onVirtualChainChanged(callback: (event: VirtualChainChangedEvent) => void): () => void {
  socket.on("virtual-chain-changed", callback);
  return () => socket.off("virtual-chain-changed", callback);
}

export function onStealthStats(callback: (event: StealthStatsEvent) => void): () => void {
  socket.on("stealth-stats", callback);
  return () => socket.off("stealth-stats", callback);
}

export function onLastBlocks(callback: (blocks: BlockAddedEvent[]) => void): () => void {
  socket.on("last-blocks", callback);
  return () => socket.off("last-blocks", callback);
}

export function requestLastBlocks(): void {
  socket.emit("last-blocks", "");
}

export function disconnectSocket(): void {
  socket.disconnect();
}

// Hook for connection status
export const useSocketConnected = () => {
  const [connected, setConnected] = useState(false);

  useEffect(() => {
    let timeoutId: NodeJS.Timeout | null = null;

    const handleConnect = () => {
      if (timeoutId) clearTimeout(timeoutId);
      timeoutId = setTimeout(() => {
        setConnected(true);
      }, 200);
    };

    const handleDisconnect = () => {
      setConnected(false);
      if (timeoutId) clearTimeout(timeoutId);
    };

    socket.on("connect", handleConnect);
    socket.on("disconnect", handleDisconnect);

    // Check initial state
    if (socket.connected) {
      setConnected(true);
    }

    return () => {
      socket.off("connect", handleConnect);
      socket.off("disconnect", handleDisconnect);
      if (timeoutId) clearTimeout(timeoutId);
    };
  }, []);

  return { connected };
};
