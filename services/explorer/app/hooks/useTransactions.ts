import { api } from "../api/http";
import { pageOffset } from "../utils/paging";
import { useAddressPage } from "./useAddressPage";

/** One page of an address's accepted transactions, newest first. */
export const useTransactions = (address: string, page: number, size: number) =>
  useAddressPage(["transaction", { address, page, size }], async () => {
    const { data } = await api.get(`/addresses/${address}/full-transactions`, {
      params: { limit: size, offset: pageOffset(page, size) },
    });
    return { rows: (data.transactions ?? []) as AddressTransaction[], total: (data.total ?? 0) as number };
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
