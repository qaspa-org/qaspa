import { useQuery } from "@tanstack/react-query";
import { api } from "../api/http";
import { isNotIndexedYet, NOT_INDEXED_RETRY_MS } from "../api/not-indexed-yet";

/** `fresh`: the page of one block, which may be newer than the index. The search asks once, to answer at once. */
export const useBlockById = (blockId: string, { fresh = false } = {}) =>
  useQuery({
    queryKey: ["block", { blockId }],
    queryFn: async () => {
      const { data } = await api.get(`/blocks/${blockId}`, { params: { includeColor: true } });
      return data as BlockData;
    },
    enabled: !!blockId,
    retry: (failureCount, error) => fresh && isNotIndexedYet(failureCount, error),
    retryDelay: NOT_INDEXED_RETRY_MS,
  });

export interface BlockData {
  header: {
    version: number;
    hashMerkleRoot: string;
    acceptedIdMerkleRoot: string;
    utxoCommitment: string;
    timestamp: string;
    bits: number;
    nonce: string;
    daaScore: string;
    blueWork: string;
    parents: {
      parentHashes: string[];
    }[];
    blueScore: string;
    pruningPoint: string;
  };
  verboseData: {
    hash: string;
    difficulty: number;
    selectedParentHash: string;
    transactionIds: string[];
    blueScore: string;
    childrenHashes: string[];
    mergeSetBluesHashes: string[];
    mergeSetRedsHashes: string[];
    isChainBlock: boolean;
  };
  extra?: {
    color?: string;
    minerAddress?: string;
    minerInfo?: string;
  };
}
