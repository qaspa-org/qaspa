/**
 * Wallet Domain Interfaces
 *
 * ISP (Interface Segregation Principle) - split into focused interfaces:
 * - WalletReader: read-only operations
 * - WalletWriter: transaction operations
 * - TransactionTracker: transaction status tracking
 */

// =============================================================================
// CORE TYPES
// =============================================================================

/**
 * UTXO (Unspent Transaction Output)
 */
export interface Utxo {
  /** Transaction ID containing this output */
  txId: string;
  /** Output index in the transaction */
  outputIndex: number;
  /** Amount in sompi */
  amount: bigint;
  /** Script public key (hex) */
  scriptPublicKey: string;
  /** DAA score when this UTXO was created */
  blockDaaScore: bigint;
  /** Whether this is a coinbase output */
  isCoinbase: boolean;
}

/**
 * Transaction output for sending
 */
export interface TransactionOutput {
  /** Destination address */
  address: string;
  /** Amount to send in sompi */
  amount: bigint;
  /** Whether this is a stealth payment */
  isStealth?: boolean;
  /** Script public key for stealth payments (pre-computed) */
  scriptPublicKey?: string;
}

/** Commit the final payout reservation before the wallet may submit it. */
export type ReservePayout = (txId: string, confirmationAnchor: string) => Promise<void>;

/**
 * Result of a transaction operation
 */
export interface TransactionResult {
  /** Whether the operation succeeded */
  success: boolean;
  /** Transaction ID(s) if successful */
  txIds?: string[];
  /** Last transaction ID (for single-tx operations) */
  txId?: string;
  /** Error message if failed */
  error?: string;
  /** Submission or its durable reservation was attempted. Do not rebuild. */
  submissionStarted?: boolean;
  /** Transaction fees paid in sompi */
  feesPaid?: bigint;
}

/**
 * Transaction status
 */
export enum TransactionStatus {
  /** Transaction is in mempool, waiting for confirmation */
  PENDING = 'PENDING',
  /** Transaction is confirmed in the DAG */
  CONFIRMED = 'CONFIRMED',
  /** Transaction failed or was rejected */
  FAILED = 'FAILED',
  /** Transaction was not found */
  NOT_FOUND = 'NOT_FOUND',
}

/**
 * Detailed transaction info
 */
export interface TransactionInfo {
  txId: string;
  status: TransactionStatus;
  confirmations?: number;
  blockHash?: string;
  blockDaaScore?: bigint;
}

// =============================================================================
// WALLET INTERFACES (ISP)
// =============================================================================

/**
 * Read-only wallet operations
 */
export interface WalletReader {
  /** Get wallet address */
  getAddress(): string;

  /** Get total balance in sompi */
  getBalance(): Promise<bigint>;

  /** Get spendable balance (excluding immature coinbase) */
  getSpendableBalance(): Promise<bigint>;

  /** Get all UTXOs */
  getUtxos(): Promise<Utxo[]>;

  /** Get spendable UTXOs (excluding immature coinbase) */
  getSpendableUtxos(): Promise<Utxo[]>;
}

/**
 * Transaction creation and broadcasting
 */
export interface WalletWriter {
  /**
   * Send a transaction with multiple outputs
   *
   * @param outputs - Transaction outputs to send
   * @param priorityFee - Optional priority fee in sompi
   * @param reservePayout - Optional durable reservation for the final payout transaction
   * @returns Transaction result with txId(s)
   */
  sendTransaction(
    outputs: TransactionOutput[],
    priorityFee?: bigint,
    reservePayout?: ReservePayout
  ): Promise<TransactionResult>;

  /**
   * Estimate fee for a transaction
   *
   * @param outputs - Transaction outputs
   * @returns Estimated fee in sompi
   */
  estimateFee(outputs: TransactionOutput[]): Promise<bigint>;
}

/**
 * Transaction status tracking
 */
export interface TransactionTracker {
  /**
   * Get transaction status
   *
   * @param txId - Transaction ID
   * @returns Transaction status
   */
  getTransactionStatus(txId: string): Promise<TransactionStatus>;

  /**
   * Get detailed transaction info
   *
   * @param txId - Transaction ID
   * @param confirmationAnchor - Selected chain block recorded before submission
   * @returns Transaction info or null if not found
   */
  getTransactionInfo(txId: string, confirmationAnchor?: string): Promise<TransactionInfo | null>;

  /**
   * Wait for transaction confirmation
   *
   * @param txId - Transaction ID
   * @param timeout - Timeout in milliseconds
   * @returns True if confirmed, false if timeout
   */
  waitForConfirmation(txId: string, timeout?: number): Promise<boolean>;
}

// =============================================================================
// COMBINED INTERFACE
// =============================================================================

/**
 * Full wallet interface combining all capabilities
 */
export interface Wallet extends WalletReader, WalletWriter, TransactionTracker {
  /** Network ID (mainnet, testnet, devnet) */
  readonly networkId: string;

  /** Whether the wallet is initialized and ready */
  isReady(): boolean;

  /** Get current virtual DAA score from network */
  getCurrentDaaScore(): Promise<bigint>;
}

// =============================================================================
// WALLET CONFIGURATION
// =============================================================================

/**
 * Wallet configuration
 */
export interface WalletConfig {
  /** Private key hex (dev only) */
  privateKey?: string;
  /** Path to encrypted key file */
  privateKeyFile?: string;
  /** Password for key file */
  keyPassword?: string;
  /** Minimum pool balance to maintain */
  minPoolBalance: bigint;
  /** Maximum outputs per transaction */
  maxOutputsPerTx: number;
  /** Maximum retry attempts for failed transactions */
  maxRetries: number;
  /** Delay between retries in ms */
  retryDelayMs: number;
}

/**
 * UTXO selection strategy
 */
export type UtxoSelectionStrategy = 'LARGEST_FIRST' | 'SMALLEST_FIRST' | 'RANDOM';

/**
 * UTXO selection options
 */
export interface UtxoSelectionOptions {
  /** Selection strategy */
  strategy?: UtxoSelectionStrategy;
  /** Minimum amount to select */
  targetAmount: bigint;
  /** Fee estimate */
  feeEstimate?: bigint;
  /** Maximum UTXOs to include */
  maxUtxos?: number;
}

/**
 * UTXO selection result
 */
export interface UtxoSelectionResult {
  /** Selected UTXOs */
  utxos: Utxo[];
  /** Total amount of selected UTXOs */
  totalAmount: bigint;
  /** Change amount (if any) */
  changeAmount: bigint;
  /** Whether selection was successful */
  success: boolean;
  /** Error message if failed */
  error?: string;
}
