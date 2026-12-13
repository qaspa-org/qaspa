import { api } from "./http";
import { config } from "../config";
import { parseSompi } from "../utils/sompi";

// === TYPES ===

export interface StealthData {
  view_tag: number;
  ephemeral_pubkey: string;
  destination_pubkey: string;
  anchor_hint?: string;
}

export interface TransactionInput {
  transaction_id: string;
  index: number;
  previous_outpoint_hash: string;
  previous_outpoint_index: number;
  signature_script: string;
  sig_op_count: number;
  previous_outpoint_amount?: string; // sompi, canonical decimal string
  previous_outpoint_script_public_key_address?: string | null;
}

export interface TransactionOutput {
  transaction_id: string;
  index: number;
  amount: string; // sompi, canonical decimal string
  script_public_key: string;
  script_public_key_address: string | null;
  script_public_key_type: string;
  accepting_block_hash: string;
  stealth_data?: StealthData;
}

export interface Transaction {
  transaction_id: string;
  hash: string;
  mass: string;
  payload: string;
  block_hash: string[];
  block_time: number;
  is_accepted: boolean;
  accepting_block_hash: string;
  accepting_block_blue_score: number;
  accepting_block_time: number;
  inputs: TransactionInput[];
  outputs: TransactionOutput[];
}

export interface Block {
  hash: string;
  daa_score: number;
  blue_score: number;
  timestamp: number;
  bits: number;
  nonce: string;
  utxo_commitment: string;
  version: number;
  parents: string[];
  transactions: string[];
  is_chain_block: boolean;
  children_hashes?: string[];
  merge_set_blues_hashes?: string[];
  merge_set_reds_hashes?: string[];
  color?: string;
}

export interface StealthOutput {
  transaction_id: string;
  output_index: number;
  view_tag: number;
  ephemeral_pubkey: string;
  destination_pubkey: string;
  amount: string; // sompi, canonical decimal string
  block_hash: string;
  block_daa_score: number;
  block_time: number;
  is_coinbase: boolean;
  is_spent: boolean;
  anchor_hint?: string;
}

export interface ViewTagsResponse {
  outputs: StealthOutput[];
  block_daa_score: number;
  total_count: number;
}

export interface ScanResult {
  outputs: StealthOutput[];
  last_daa_score: number;
  has_more: boolean;
}

export interface ListOutputsResult {
  outputs: StealthOutput[];
  next_cursor?: string;
}

export interface StealthStats {
  total_outputs: number;
  total_unspent: number;
  total_amount_sompi: string; // sompi, canonical decimal string
  unspent_amount_sompi: string; // sompi, canonical decimal string
}

export interface BlockDagInfo {
  source: "index";
  blockCount: string;
  indexedChainBlockHash?: string;
  indexedChainDaaScore?: string;
  difficulty?: number;
  indexedPruningPointHash?: string;
  readinessEndpoint: "/ready";
}

export interface CoinSupply {
  circulatingSompi: string;
  circulatingSupply: number; // Legacy floored whole coins; never use for accounting.
  circulatingSupplyRounding: "floor-whole-coins";
  maxSupplyAvailable: false;
  source: "indexed-utxos";
  readinessEndpoint: "/ready";
}

export interface UnavailableInfo {
  available: false;
  reason: string;
  readinessEndpoint?: "/ready";
}

export type NetworkInfo = UnavailableInfo;

export interface MempoolTransaction {
  transaction_id: string;
  fee: string; // sompi, canonical decimal string
  mass: number;
  fee_rate: number;
  inputs_count: number;
  outputs_count: number;
  total_amount: string; // sompi, canonical decimal string
  is_orphan?: boolean;
  received_at: string;
}

export interface MempoolInfo {
  size: number;
  total_fees: string; // sompi, canonical decimal string
  transactions: MempoolTransaction[];
  last_updated: string;
}

export interface FeeEstimate {
  available: true;
  priority_bucket: {
    low: number;
    normal: number;
    high: number;
  };
  mempool_size: number;
  last_updated: string;
}

export interface HashRate {
  available: boolean;
  hashrate?: number;
  hashrate_formatted?: string;
  difficulty?: number;
  window_size?: number;
  last_updated?: string;
}

export interface DailyTransactionCount {
  date: string;
  timestamp: number;
  total: number;
  regular: number;
  coinbase: number;
}

export interface TransactionCountHistory {
  counts: DailyTransactionCount[];
  days: number;
}

export interface Balance {
  address: string;
  balance: string; // sompi, canonical decimal string
}

export interface Utxo {
  address: string;
  outpoint: {
    transaction_id: string;
    index: number;
  };
  utxo_entry: {
    amount: string; // sompi, canonical decimal string
    script_public_key: string;
    block_daa_score: number;
    is_coinbase: boolean;
  };
}

// === BLOCKS ===

export async function getBlock(hash: string, includeColor = true): Promise<Block> {
  const { data } = await api.get(`/blocks/${hash}`, {
    params: { includeColor },
  });
  return data;
}

export async function getBlocks(limit = 20, lowHash?: string): Promise<Block[]> {
  const { data } = await api.get("/blocks", {
    params: { limit, lowHash },
  });
  return data;
}

// === TRANSACTIONS ===

export async function getTransaction(
  txid: string,
  resolvePreviousOutpoints: "no" | "light" | "full" = "light"
): Promise<Transaction> {
  const { data } = await api.get<Transaction>(`/transactions/${txid}`, {
    params: { resolve_previous_outpoints: resolvePreviousOutpoints },
  });
  return data;
}

export async function searchTransactions(txids: string[]): Promise<Transaction[]> {
  const { data } = await api.post<Transaction[]>("/transactions/search", {
    transactionIds: txids,
  });
  return data;
}

// === ADDRESSES ===

export async function getAddressBalance(address: string): Promise<Balance> {
  // Reject stealth address queries
  if (
    address.startsWith(config.network.stealthPrefix + ":") ||
    address.startsWith("qs:") ||
    address.startsWith("qstest:")
  ) {
    throw new Error("Cannot get balance for stealth address");
  }

  const { data } = await api.get(`/addresses/${address}/balance`);
  return data;
}

export async function getAddressUtxos(address: string): Promise<Utxo[]> {
  if (
    address.startsWith(config.network.stealthPrefix + ":") ||
    address.startsWith("qs:") ||
    address.startsWith("qstest:")
  ) {
    throw new Error("Cannot get UTXOs for stealth address");
  }

  const { data } = await api.get(`/addresses/${address}/utxos`);
  return data;
}

export async function getAddressTransactions(
  address: string,
  limit = 20,
  offset = 0
): Promise<Transaction[]> {
  const { data } = await api.get(`/addresses/${address}/full-transactions`, {
    params: { limit, offset, resolve_previous_outpoints: "light" },
  });
  return data;
}

export async function getAddressTransactionCount(address: string): Promise<number> {
  const { data } = await api.get(`/addresses/${address}/transactions-count`);
  return data.total;
}

// === STEALTH (Qaspa-specific) ===

export async function getBlockViewTags(blockHash: string): Promise<ViewTagsResponse> {
  const { data } = await api.get(`/blocks/${blockHash}/view-tags`);
  return data;
}

export async function getStealthOutputs(
  limit = 100,
  cursor?: string,
  unspentOnly = false,
  anchor?: string
): Promise<ListOutputsResult> {
  const { data } = await api.get("/stealth/outputs", {
    params: { limit, cursor, unspent_only: unspentOnly, anchor: anchor || undefined },
  });
  return data;
}

export async function scanStealthOutputs(
  viewTag: number,
  fromDaa = 0,
  limit = 1000
): Promise<ScanResult> {
  const { data } = await api.get("/stealth/scan", {
    params: { view_tag: viewTag, from_daa: fromDaa, limit },
  });
  return data;
}

export async function getStealthStats(): Promise<StealthStats> {
  const { data } = await api.get<StealthStats>("/stealth/stats");
  return data;
}

// === INFO ===

export async function getBlockDagInfo(): Promise<BlockDagInfo> {
  const { data } = await api.get("/info/blockdag");
  return data;
}

export async function getCoinSupply(): Promise<CoinSupply> {
  const { data } = await api.get("/info/coinsupply");
  return data;
}

export async function getCirculatingSupply(): Promise<string> {
  // The legacy endpoint is plain text. Disable Axios' JSON-number conversion.
  const { data } = await api.get<string>("/info/coinsupply/circulating", {
    responseType: "text",
    transformResponse: [(body: string) => body],
  });
  return parseSompi(data).toString();
}

export async function getTotalSupply(): Promise<UnavailableInfo> {
  const { data } = await api.get("/info/coinsupply/total");
  return data;
}

export async function getNetworkInfo(): Promise<NetworkInfo> {
  const { data } = await api.get("/info/network");
  return data;
}

export async function getHalving(): Promise<UnavailableInfo> {
  const { data } = await api.get("/info/halving");
  return data;
}

export async function getMarketData(): Promise<{
  price: number;
  change_24h: number;
  market_cap: number;
  volume_24h: number;
}> {
  const { data } = await api.get("/info/market-data");
  return data;
}

// === HEALTH ===

export async function ping(): Promise<string> {
  const { data } = await api.get("/ping");
  return data;
}

export async function health(): Promise<{
  status: string;
  database: string;
  version: string;
  features: { stealth: boolean };
}> {
  const { data } = await api.get("/health");
  return data;
}

// === MEMPOOL ===

export async function getMempoolTransactions(
  limit = 100,
  sortBy: "fee_rate" | "fee" | "amount" = "fee_rate",
  order: "asc" | "desc" = "desc"
): Promise<MempoolInfo> {
  const { data } = await api.get<MempoolInfo>("/mempool/transactions", {
    params: { limit, sort: sortBy, order },
  });
  return data;
}

export async function getMempoolSize(): Promise<{ size: number }> {
  const { data } = await api.get<{ size: number }>("/mempool/size");
  return data;
}

export async function getFeeEstimate(): Promise<FeeEstimate> {
  const { data } = await api.get<FeeEstimate | UnavailableInfo>("/info/fee-estimate");
  if (!data.available) throw new Error(data.reason);
  return data;
}

export async function getHashrate(): Promise<HashRate> {
  const { data } = await api.get<HashRate>("/info/hashrate");
  return data;
}

export async function getTransactionCountHistory(days = 30): Promise<TransactionCountHistory> {
  const { data } = await api.get<TransactionCountHistory>("/transactions/count", {
    params: { days },
  });
  return data;
}
