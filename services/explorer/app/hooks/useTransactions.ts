import { api } from "../api/http";
import { useQuery } from "@tanstack/react-query";

export const useTransactions = (
  address: string,
  limit: number = 50,
  before: number,
  after: number,
  fields: string,
  resolve_previous_outpoints: "no" | "light" | "full",
) =>
  useQuery({
    queryKey: ["transaction", { address, before, after, limit, fields, resolve_previous_outpoints }],
    queryFn: async () => {
      // API uses offset-based pagination, convert before/after to offset
      // before > 0 means we're going forward, use before as offset hint
      // after > 0 means we're going backward
      let offset = 0;
      if (before > 0) {
        offset = before;
      } else if (after > 0) {
        offset = Math.max(0, after - limit);
      }

      const response = await api.get(`/addresses/${address}/full-transactions`, {
        params: {
          limit,
          offset,
        },
      });

      const data = response.data as { transactions: AddressTransaction[]; total: number };
      const total = data.total || 0;
      const transactions = data.transactions || [];
      const currentOffset = offset;

      // Calculate pagination info with explicit boundary checks
      const hasNextPage = currentOffset + transactions.length < total;
      const hasPrevPage = currentOffset > 0;

      return {
        transactions,
        // Simulate cursor-based pagination using offset
        nextBefore: hasNextPage ? currentOffset + limit : 0,
        nextAfter: hasPrevPage ? currentOffset : 0,
        xPageCount: total > 0 ? Math.ceil(total / limit) : 0,
        hasNextPage,
        hasPrevPage,
        total,
      };
    },
  });

/** One accepted transaction in an address's history: what it paid to the address and what it spent from it. */
export interface AddressTransaction {
  transactionId: string;
  blockDaaScore: number;
  blockTime: number; // ms
  received: string; // sompi, canonical decimal string
  spent: string; // sompi, canonical decimal string
}

export interface PreviousOutpointResolved {
  transaction_id: string;
  index: number;
  amount: string; // sompi, canonical decimal string
  script_public_key: string;
  script_public_key_address: string;
  script_public_key_type: string;
  accepting_block_hash: string;
}

export interface Input {
  transaction_id: string;
  index: number;
  previous_outpoint_hash: string;
  previous_outpoint_index: string;
  previous_outpoint_resolved?: PreviousOutpointResolved;
  previous_outpoint_address?: string;
  previous_outpoint_amount?: string; // sompi, canonical decimal string
  signature_script: string;
  sig_op_count: string;
}

export interface Output {
  transaction_id: string;
  index: number;
  amount: string; // sompi, canonical decimal string
  script_public_key: string;
  script_public_key_address: string;
  script_public_key_type: string;
  accepting_block_hash: string;
}

export interface Transaction {
  subnetwork_id: string;
  transaction_id: string;
  hash: string;
  mass?: string | null;
  payload?: string | null;
  block_hash: string[];
  block_time: number;
  is_accepted: boolean;
  accepting_block_hash?: string;
  accepting_block_blue_score?: number;
  accepting_block_time?: number;
  inputs?: Input[];
  outputs?: Output[];
}
