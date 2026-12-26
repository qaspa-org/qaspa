/**
 * Kaspa Wallet Adapter
 *
 * Implements Wallet interface using kaspa-wasm SDK.
 * Uses RpcClient for UTXO queries and Generator for transaction building.
 */

import {
  RpcClient,
  PrivateKey,
  Generator,
  PendingTransaction,
  type IGeneratorSettingsObject,
  type IPaymentOutput,
} from 'kaspa-wasm';
import { Mutex } from 'async-mutex';

import {
  TransactionStatus,
  type Wallet,
  type BeforePayoutSubmit,
  type WalletConfig,
  type Utxo,
  type TransactionOutput,
  type TransactionResult,
  type TransactionInfo,
} from '../domain/wallet.interface';
import {
  filterMatureCoinbase,
  filterDust,
  DUST_THRESHOLD,
  estimateTransactionFee,
} from '../application/utxo-selector';
import { poolMetrics } from '../../monitoring/metrics';
import { getErrorMessage } from '../../utils/errors';
import logger from '../../utils/logger';
import { decryptPrivateKey } from './key-encryption';

// =============================================================================
// CONSTANTS
// =============================================================================

/**
 * Default transaction confirmation timeout (60 seconds)
 */
const DEFAULT_CONFIRMATION_TIMEOUT_MS = 60000;

/**
 * Confirmation check interval (2 seconds)
 */
const CONFIRMATION_CHECK_INTERVAL_MS = 2000;

/**
 * Max age for pending transaction tracking (10 minutes)
 * After this time, entries are cleaned up
 */
const PENDING_TX_MAX_AGE_MS = 600000;

// =============================================================================
// TYPES
// =============================================================================

/**
 * Information about a pending transaction for UTXO tracking
 */
interface PendingTxInfo {
  /** UTXO outpoints used as inputs (format: "txId:index") */
  inputOutpoints: Set<string>;
  /** Timestamp when transaction was submitted */
  submittedAt: number;
}

// =============================================================================
// KASPA WALLET ADAPTER
// =============================================================================

export class KaspaWalletAdapter implements Wallet {
  readonly networkId: string;

  private readonly privateKey: PrivateKey;
  private readonly address: string;
  private readonly rpc: RpcClient;
  private readonly config: WalletConfig;

  /** Mutex to prevent concurrent transactions (double-spend protection) */
  private readonly txMutex = new Mutex();

  /** Whether wallet is initialized */
  private initialized = false;

  /**
   * Pending transactions tracking for UTXO-based confirmation verification.
   * Maps txId -> info about input UTXOs used.
   * Used to verify transaction confirmation by checking if inputs were spent.
   */
  private readonly pendingTransactions = new Map<string, PendingTxInfo>();

  constructor(
    rpc: RpcClient,
    networkId: string,
    privateKeyHex: string,
    config: WalletConfig
  ) {
    this.rpc = rpc;
    this.networkId = networkId;
    this.config = config;

    // Initialize private key
    this.privateKey = new PrivateKey(privateKeyHex);

    // Derive address from public key
    this.address = this.privateKey.toPublicKey().toAddress(networkId).toString();

    this.initialized = true;

    logger.info(`Wallet initialized (address: ${this.address})`);
  }

  // ===========================================================================
  // WALLET READER
  // ===========================================================================

  isReady(): boolean {
    return this.initialized;
  }

  getAddress(): string {
    return this.address;
  }

  async getBalance(): Promise<bigint> {
    const utxos = await this.getUtxos();
    return utxos.reduce((sum, u) => sum + u.amount, 0n);
  }

  async getSpendableBalance(): Promise<bigint> {
    const utxos = await this.getSpendableUtxos();
    return utxos.reduce((sum, u) => sum + u.amount, 0n);
  }

  async getUtxos(): Promise<Utxo[]> {
    try {
      const response = await this.rpc.getUtxosByAddresses([this.address]);
      const entries = response.entries;

      return entries.map((entry) => this.mapUtxoEntry(entry));
    } catch (error) {
      const message = getErrorMessage(error);
      logger.error(`Failed to get UTXOs: ${message}`);
      throw error;
    }
  }

  async getSpendableUtxos(): Promise<Utxo[]> {
    const utxos = await this.getUtxos();
    const currentDaaScore = await this.getCurrentDaaScore();

    // Filter immature coinbase and dust
    const mature = filterMatureCoinbase(utxos, currentDaaScore);
    const spendable = filterDust(mature);

    // Update metrics
    poolMetrics.walletSpendableUtxos.set(spendable.length);

    return spendable;
  }

  async getCurrentDaaScore(): Promise<bigint> {
    try {
      const dagInfo = await this.rpc.getBlockDagInfo();
      return dagInfo.virtualDaaScore;
    } catch (error) {
      const message = getErrorMessage(error);
      logger.error(`Failed to get DAA score: ${message}`);
      throw error;
    }
  }

  // ===========================================================================
  // WALLET WRITER
  // ===========================================================================

  async sendTransaction(
    outputs: TransactionOutput[],
    priorityFee = 0n,
    beforePayoutSubmit?: BeforePayoutSubmit
  ): Promise<TransactionResult> {
    // Use mutex to prevent concurrent transactions
    return this.txMutex.runExclusive(async () => {
      return this.sendTransactionInternal(outputs, priorityFee, beforePayoutSubmit);
    });
  }

  private async sendTransactionInternal(
    outputs: TransactionOutput[],
    priorityFee: bigint,
    beforePayoutSubmit?: BeforePayoutSubmit
  ): Promise<TransactionResult> {
    if (outputs.length === 0) {
      return { success: false, error: 'No outputs provided' };
    }

    // Filter dust outputs
    const validOutputs = outputs.filter((o) => o.amount >= DUST_THRESHOLD);
    const skippedCount = outputs.length - validOutputs.length;

    if (skippedCount > 0 && beforePayoutSubmit) {
      return { success: false, error: 'Payout contains a dust output' };
    }

    if (skippedCount > 0) {
      logger.warn(`Skipping ${String(skippedCount)} dust outputs`);
    }

    if (validOutputs.length === 0) {
      return { success: false, error: 'All outputs are dust' };
    }

    try {
      // 1. Get spendable UTXOs
      const utxos = await this.getSpendableUtxos();
      const balance = utxos.reduce((sum, u) => sum + u.amount, 0n);

      // 2. Calculate total required
      const totalRequired = validOutputs.reduce((sum, o) => sum + o.amount, 0n);

      if (balance < totalRequired) {
        return {
          success: false,
          error: `Insufficient balance: have ${balance.toString()}, need ${totalRequired.toString()}`,
        };
      }

      // 3. Get UTXOs for generator
      const utxoResponse = await this.rpc.getUtxosByAddresses([this.address]);
      const entries = utxoResponse.entries;

      if (entries.length === 0) {
        return {
          success: false,
          error: 'No UTXOs available for transaction',
        };
      }

      // 4. Build generator outputs (address outputs and/or raw ScriptPublicKey outputs).
      // For stealth payouts we pass the pre-built ScriptPublicKey (version 16 + 66-byte script).
      const generatorOutputs = validOutputs.map((o) => {
        if (o.scriptPublicKey) {
          return {
            amount: o.amount,
            scriptPublicKey: {
              version: 16,
              script: o.scriptPublicKey,
            },
          };
        }

        return {
          address: o.address,
          amount: o.amount,
        } satisfies IPaymentOutput;
      });

      // 5. Create Generator for transaction building
      const generatorSettings: IGeneratorSettingsObject = {
        entries,
        outputs: generatorOutputs,
        changeAddress: this.address,
        priorityFee,
        networkId: this.networkId,
      };

      const generator = new Generator(generatorSettings);

      // 6. Generate, sign, and submit transactions
      const txIds: string[] = [];
      let totalFees = 0n;
      let payoutPrepared = false;

      // Note: generator.next() returns Promise<any> in SDK types, but actually returns
      // PendingTransaction | undefined. We cast to unknown first for safety.
      let pendingRaw: unknown;
      while ((pendingRaw = await generator.next()) != null) {
        const pending = pendingRaw as PendingTransaction;

        // Sign the transaction
        pending.sign([this.privateKey]);

        // Extract input UTXOs before submit for confirmation tracking
        const inputOutpoints = this.extractInputOutpoints(pending);

        // Intermediate generator transactions only consolidate wallet inputs.
        // Persist the final payment identity before submitting any miner outputs.
        if (beforePayoutSubmit) {
          if (payoutPrepared || (pending.type !== 'batch' && pending.type !== 'final')) {
            throw new Error('Unexpected transaction type in payout generator');
          }
          if (pending.type === 'final') {
            if (pending.paymentAmount !== totalRequired) {
              throw new Error('Generated payout amount does not match the reserved outputs');
            }
            const { sink } = await this.rpc.getSink();
            await beforePayoutSubmit(pending.id, sink);
            payoutPrepared = true;
          }
        }

        // Submit to network using PendingTransaction.submit()
        const txId = await pending.submit(this.rpc);
        txIds.push(txId);
        totalFees += pending.feeAmount;

        // Track pending transaction for UTXO-based confirmation verification
        if (!beforePayoutSubmit) {
          this.pendingTransactions.set(txId, { inputOutpoints, submittedAt: Date.now() });
        }

        logger.info(`Transaction submitted (txId: ${txId}, inputs: ${String(inputOutpoints.size)})`);
      }

      if (txIds.length === 0 || (beforePayoutSubmit && !payoutPrepared)) {
        return { success: false, error: 'No transactions generated' };
      }

      // Update metrics
      poolMetrics.walletTransactionsTotal.labels({ status: 'success' }).inc(txIds.length);

      return {
        success: true,
        txIds,
        txId: txIds[txIds.length - 1], // Last transaction ID
        feesPaid: totalFees,
      };
    } catch (error) {
      const message = getErrorMessage(error);
      logger.error(`Transaction failed: ${message}`);

      poolMetrics.walletTransactionsTotal.labels({ status: 'failed' }).inc();

      return { success: false, error: message };
    }
  }

  async estimateFee(outputs: TransactionOutput[]): Promise<bigint> {
    // Get UTXO count estimate
    const utxos = await this.getSpendableUtxos();
    const totalRequired = outputs.reduce((sum, o) => sum + o.amount, 0n);

    // Estimate how many UTXOs we'll need
    let accumulated = 0n;
    let inputCount = 0;
    for (const utxo of utxos) {
      accumulated += utxo.amount;
      inputCount++;
      if (accumulated >= totalRequired) break;
    }

    return estimateTransactionFee(inputCount, outputs.length);
  }

  // ===========================================================================
  // TRANSACTION TRACKER
  // ===========================================================================

  async getPayoutConfirmation(txId: string, broadcastAnchor: string): ReturnType<Wallet['getPayoutConfirmation']> {
    // This RPC caps each response. Follow the added chain from the durable anchor.
    let startHash = broadcastAnchor;
    const visited = new Set([startHash]);
    while (true) {
      const chain = await this.rpc.getVirtualChainFromBlock({ startHash, includeAcceptedTransactionIds: true });
      const accepted = chain.acceptedTransactionIds.find((block) => block.acceptedTransactionIds.includes(txId));
      if (accepted) {
        const blockHash = accepted.acceptingBlockHash;
        const { block } = await this.rpc.getBlock({ hash: blockHash, includeTransactions: false });
        return { blockHash, blockDaaScore: block.header.daaScore };
      }
      const next = chain.addedChainBlockHashes.at(-1);
      if (!next || visited.has(next)) return null;
      visited.add(next);
      startHash = next;
    }
  }

  async getTransactionStatus(txId: string): Promise<TransactionStatus> {
    const info = await this.getTransactionInfo(txId);
    return info?.status ?? TransactionStatus.NOT_FOUND;
  }

  async getTransactionInfo(txId: string): Promise<TransactionInfo | null> {
    // Periodic cleanup of old pending tx tracking entries
    this.cleanupPendingTransactions();

    try {
      // Check if transaction is a valid hash format
      if (!txId || txId.length !== 64) {
        return null;
      }

      // Step 1: Check mempool - if in mempool, definitely PENDING
      const isInMempool = await this.checkMempool(txId);
      if (isInMempool) {
        return { txId, status: TransactionStatus.PENDING };
      }

      // Step 2: If not in mempool, use UTXO tracking to verify confirmation
      // This prevents false positives where tx is not yet propagated or was rejected
      const pendingInfo = this.pendingTransactions.get(txId);

      if (pendingInfo && pendingInfo.inputOutpoints.size > 0) {
        // We have tracking info - check if input UTXOs were spent
        const inputsStillPresent = await this.hasOutpointsInUtxos(pendingInfo.inputOutpoints);

        if (!inputsStillPresent) {
          // Input UTXOs are gone - transaction was confirmed
          // Remove from pending tracking
          this.pendingTransactions.delete(txId);
          logger.debug(`Transaction confirmed via UTXO tracking: ${txId}`);
          return { txId, status: TransactionStatus.CONFIRMED };
        }

        // Input UTXOs still present - transaction not yet confirmed
        // Could be: still propagating, or rejected
        // Keep returning PENDING to allow retry
        logger.debug(`Transaction inputs still present, assuming PENDING: ${txId}`);
        return { txId, status: TransactionStatus.PENDING };
      }

      // Step 3: No tracking info (tx submitted before restart or from external source)
      // This is a fallback for backwards compatibility
      // We cannot reliably determine status without tracking info
      // Return NOT_FOUND to indicate we don't know the status
      logger.debug(`No tracking info for tx ${txId}, returning NOT_FOUND`);
      return { txId, status: TransactionStatus.NOT_FOUND };
    } catch (error) {
      const message = getErrorMessage(error);
      logger.error(`Failed to get transaction info: ${message}`);
      return { txId, status: TransactionStatus.NOT_FOUND };
    }
  }

  /**
   * Check if transaction is in mempool
   */
  private async checkMempool(txId: string): Promise<boolean> {
    try {
      const mempool = await this.rpc.getMempoolEntries({ includeOrphanPool: false, filterTransactionPool: false });

      // Extract transaction IDs from mempool response
      // kaspa-wasm may use different structures, so we try multiple approaches
      const mempoolTxIds: string[] = [];

      // Type-safe extraction from various possible response formats
      const response = mempool as unknown as Record<string, unknown>;

      // Try 'entries' array (common kaspa-wasm format)
      const entries = (response.entries ?? response.mempoolEntries) as unknown[];
      if (Array.isArray(entries)) {
        for (const entry of entries) {
          const e = entry as Record<string, unknown>;
          // Try direct transactionId
          if (typeof e.transactionId === 'string') {
            mempoolTxIds.push(e.transactionId);
          }
          // Try nested entry.transaction.id
          const entryObj = e.entry as Record<string, unknown> | undefined;
          const txObj = entryObj?.transaction as Record<string, unknown> | undefined;
          if (typeof txObj?.id === 'string') {
            mempoolTxIds.push(txObj.id);
          }
          // Try transaction.id directly
          const directTx = e.transaction as Record<string, unknown> | undefined;
          if (typeof directTx?.id === 'string') {
            mempoolTxIds.push(directTx.id);
          }
        }
      }

      return mempoolTxIds.includes(txId);
    } catch {
      // If mempool check fails, return false (not in mempool)
      logger.debug(`Mempool check failed for ${txId}`);
      return false;
    }
  }

  async waitForConfirmation(
    txId: string,
    timeout = DEFAULT_CONFIRMATION_TIMEOUT_MS
  ): Promise<boolean> {
    const startTime = Date.now();

    while (Date.now() - startTime < timeout) {
      const status = await this.getTransactionStatus(txId);

      switch (status) {
        case TransactionStatus.CONFIRMED:
          return true;
        case TransactionStatus.FAILED:
        case TransactionStatus.NOT_FOUND:
          return false;
        case TransactionStatus.PENDING:
          // Wait and check again
          await new Promise((resolve) =>
            setTimeout(resolve, CONFIRMATION_CHECK_INTERVAL_MS)
          );
          break;
      }
    }

    logger.warn(`Transaction confirmation timeout (txId: ${txId})`);
    return false;
  }

  // ===========================================================================
  // HELPERS
  // ===========================================================================

  /**
   * Map kaspa-wasm UTXO entry to our Utxo type
   * Note: kaspa-wasm types may vary - we use safe optional access
   */
  private mapUtxoEntry(entry: unknown): Utxo {
    const e = entry as {
      outpoint?: { transactionId?: string; index?: number };
      address?: string;
      amount?: bigint | string | number;
      scriptPublicKey?: { version?: number; script?: string } | string;
      blockDaaScore?: bigint | string | number;
      isCoinbase?: boolean;
    };

    return {
      txId: e.outpoint?.transactionId ?? '',
      outputIndex: e.outpoint?.index ?? 0,
      amount: BigInt(e.amount ?? 0),
      scriptPublicKey: typeof e.scriptPublicKey === 'string'
        ? e.scriptPublicKey
        : e.scriptPublicKey?.script ?? '',
      blockDaaScore: BigInt(e.blockDaaScore ?? 0),
      isCoinbase: e.isCoinbase ?? false,
    };
  }

  /**
   * Extract input UTXO outpoints from a PendingTransaction
   * Used for UTXO-based transaction confirmation tracking
   */
  private extractInputOutpoints(pending: PendingTransaction): Set<string> {
    const outpoints = new Set<string>();

    try {
      // getUtxoEntries returns array of UTXO entries used by transaction
      const utxoEntries = pending.getUtxoEntries();

      for (const entry of utxoEntries) {
        const e = entry as {
          outpoint?: { transactionId?: string; index?: number };
        };

        if (e.outpoint?.transactionId !== undefined && e.outpoint?.index !== undefined) {
          outpoints.add(`${e.outpoint.transactionId}:${String(e.outpoint.index)}`);
        }
      }
    } catch (error) {
      logger.warn(`Failed to extract input outpoints: ${getErrorMessage(error)}`);
    }

    return outpoints;
  }

  /**
   * Check if any of the given outpoints are still in our current UTXOs
   * Returns true if at least one outpoint is found (meaning tx NOT confirmed)
   */
  private async hasOutpointsInUtxos(outpoints: Set<string>): Promise<boolean> {
    if (outpoints.size === 0) return false;

    try {
      const currentUtxos = await this.getUtxos();
      const currentOutpoints = new Set(
        currentUtxos.map((u) => `${u.txId}:${String(u.outputIndex)}`)
      );

      for (const outpoint of outpoints) {
        if (currentOutpoints.has(outpoint)) {
          return true; // Found at least one - tx not confirmed
        }
      }

      return false; // None found - inputs were spent, tx confirmed
    } catch (error) {
      logger.warn(`Failed to check outpoints in UTXOs: ${getErrorMessage(error)}`);
      return true; // On error, assume not confirmed (safe default)
    }
  }

  /**
   * Cleanup old pending transaction entries
   */
  private cleanupPendingTransactions(): void {
    const now = Date.now();
    const expiredTxIds: string[] = [];

    for (const [txId, info] of this.pendingTransactions.entries()) {
      if (now - info.submittedAt > PENDING_TX_MAX_AGE_MS) {
        expiredTxIds.push(txId);
      }
    }

    for (const txId of expiredTxIds) {
      this.pendingTransactions.delete(txId);
      logger.debug(`Cleaned up expired pending tx tracking: ${txId}`);
    }
  }
}

// =============================================================================
// FACTORY
// =============================================================================

/**
 * Create wallet adapter from configuration
 */
export async function createWalletAdapter(
  rpc: RpcClient,
  networkId: string,
  config: WalletConfig
): Promise<KaspaWalletAdapter> {
  let privateKeyHex: string;

  if (config.privateKey) {
    // Use direct private key (dev only!)
    privateKeyHex = config.privateKey;
    logger.warn('Using private key from config - NOT recommended for production!');
  } else if (config.privateKeyFile) {
    // Load from encrypted file
    if (!config.keyPassword) {
      throw new Error('Key password required for encrypted key file (set WALLET_KEY_PASSWORD)');
    }
    privateKeyHex = await decryptPrivateKey(config.privateKeyFile, config.keyPassword);
    logger.info('Loaded encrypted private key from file');
  } else {
    throw new Error('No private key configured - set WALLET_PRIVATE_KEY or WALLET_PRIVATE_KEY_FILE');
  }

  // Update balance metric
  const wallet = new KaspaWalletAdapter(rpc, networkId, privateKeyHex, config);
  const balance = await wallet.getBalance();
  poolMetrics.walletBalance.set(Number(balance));

  return wallet;
}
