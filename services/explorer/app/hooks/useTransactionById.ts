import { useQuery } from "@tanstack/react-query";
import { AxiosError } from "axios";
import { api } from "../api/http";
import { isNotIndexedYet, NOT_INDEXED_RETRY_MS } from "../api/not-indexed-yet";

/** `fresh`: the page of one transaction, which may be newer than the index. The search asks once, to answer at once. */
export const useTransactionById = (transactionId: string, { fresh = false } = {}) =>
  useQuery({
    queryKey: ["transaction", { transactionId }],
    queryFn: async () => {
      const { data } = await api.get(`/transactions/${transactionId}`, {
        params: { resolve_previous_outpoints: "light" },
      });
      return data as TransactionData;
    },
    enabled: !!transactionId,
    retry: (failureCount, error) => {
      if (fresh && isNotIndexedYet(failureCount, error)) return true;
      // Don't retry on 4xx client errors (not found, bad request, etc.)
      if (error instanceof AxiosError && error.response?.status) {
        const status = error.response.status;
        if (status >= 400 && status < 500) {
          return false;
        }
      }
      return failureCount < 3;
    },
    retryDelay: (attemptIndex, error) =>
      isNotIndexedYet(0, error) ? NOT_INDEXED_RETRY_MS : Math.min(1000 * 2 ** attemptIndex, 10000),
  });

export interface TransactionData {
  subnetwork_id: string;
  transaction_id: string;
  hash: string;
  mass: string;
  payload: string; // lowercase hex
  payload_available?: boolean; // absent on older APIs: not verified
  block_hash: string[];
  block_time: number;
  is_accepted: boolean;
  accepting_block_hash: string | null;
  accepting_block_blue_score: number | null;
  accepting_block_time: number | null;
  inputs: Array<{
    transaction_id: string;
    index: number;
    previous_outpoint_hash: string;
    previous_outpoint_index: string;
    previous_outpoint_resolved?: {
      transaction_id: string;
      index: number;
      amount: string; // sompi, canonical decimal string
      script_public_key: string;
      script_public_key_address: string;
      script_public_key_type: string;
      script_version?: number;
      accepting_block_hash: string;
    };
    previous_outpoint_address: string;
    previous_outpoint_amount: string; // sompi, canonical decimal string
    signature_script: string;
    sig_op_count: string;
  }> | null;
  outputs: Array<{
    transaction_id: string;
    index: number;
    amount: string; // sompi, canonical decimal string
    script_public_key: string;
    script_public_key_address: string | null;
    script_public_key_type: string;
    script_version?: number;
    accepting_block_hash: string;
    is_spent?: boolean; // indexed selected-chain state (services/api TxOutputDTO)
    spending_transaction_id?: string;
    stealth_data?: {
      view_tag: number;
      ephemeral_pubkey: string;
      destination_pubkey: string;
      anchor_hint?: string;
    };
  }> | null;
}
