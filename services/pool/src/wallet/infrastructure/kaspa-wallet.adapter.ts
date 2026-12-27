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
  type IGetVirtualChainFromBlockResponse,
  type IPaymentOutput,
} from 'kaspa-wasm';
import { Mutex } from 'async-mutex';

import {
  TransactionStatus,
  type Wallet,
  type WalletConfig,
  type Utxo,
  type TransactionOutput,
  type TransactionResult,
  type TransactionInfo,
  type ReservePayout,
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

// Bound each scan so an unavailable or pruned anchor never blocks settlement of other payouts.
const MAX_CHAIN_PAGES = 64;
const TRANSIENT_TRACKING_MS = 600000;
// Settling debits the miner for good, so wait until a reorg cannot undo the acceptance.
const PAYOUT_CONFIRMATIONS = 100;
const MAX_CONFIRMATION_SCANS = 1024;
const CONFIRMATION_SCAN_IDLE_MS = 3600000;

export class KaspaWalletAdapter implements Wallet {
  readonly networkId: string;

  private readonly privateKey: PrivateKey;
  private readonly address: string;
  private readonly rpc: RpcClient;
  private readonly config: WalletConfig;
  private readonly txMutex = new Mutex();
  private initialized = false;

  // Convenience tracking for non-payout callers. Payouts supply their persisted anchor.
  private readonly transactionAnchors = new Map<string, { hash: string; expiresAt: number }>();

  // Inputs of recently sent transactions, by outpoint. The node's UTXO set lists them until
  // acceptance. A payout that spends them again is rejected after its balances are reserved,
  // and those reservations then stay until an operator resolves them.
  private readonly spentInputs = new Map<string, number>();

  // Cache only continuation positions. The persisted anchor remains the restart authority.
  private readonly confirmationScans = new Map<string, { cursor: string; expiresAt: number }>();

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
    const spendable = filterDust(mature).filter((utxo) => !this.isSpent(utxo));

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
    reservePayout?: ReservePayout
  ): Promise<TransactionResult> {
    // Use mutex to prevent concurrent transactions
    return this.txMutex.runExclusive(async () => {
      return this.sendTransactionInternal(outputs, priorityFee, reservePayout);
    });
  }

  private async sendTransactionInternal(
    outputs: TransactionOutput[],
    priorityFee: bigint,
    reservePayout?: ReservePayout
  ): Promise<TransactionResult> {
    if (outputs.length === 0) {
      return { success: false, error: 'No outputs provided' };
    }

    // Filter dust outputs
    const validOutputs = outputs.filter((o) => o.amount >= DUST_THRESHOLD);
    const skippedCount = outputs.length - validOutputs.length;

    if (reservePayout && skippedCount > 0) {
      return { success: false, error: 'Payout batch contains dust outputs' };
    }

    if (skippedCount > 0) {
      logger.warn(`Skipping ${String(skippedCount)} dust outputs`);
    }

    if (validOutputs.length === 0) {
      return { success: false, error: 'All outputs are dust' };
    }

    let submissionStarted = false;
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
      // The generator checks neither maturity nor what this wallet has already spent.
      const { sink, virtualDaaScore } = await this.rpc.getBlockDagInfo();
      const entries = utxoResponse.entries.filter((entry) => {
        const utxo = this.mapUtxoEntry(entry);
        return filterMatureCoinbase([utxo], virtualDaaScore).length > 0 && !this.isSpent(utxo);
      });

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

      // Note: generator.next() returns Promise<any> in SDK types, but actually returns
      // PendingTransaction | undefined. We cast to unknown first for safety.
      for (const [id, anchor] of this.transactionAnchors) {
        if (anchor.expiresAt <= Date.now()) this.transactionAnchors.delete(id);
      }
      for (const [outpoint, expiresAt] of this.spentInputs) {
        if (expiresAt <= Date.now()) this.spentInputs.delete(outpoint);
      }

      let payoutSubmitted = false;
      let pendingRaw: unknown;
      while ((pendingRaw = await generator.next()) != null) {
        const pending = pendingRaw as PendingTransaction;

        // Sign the transaction
        pending.sign([this.privateKey]);

        // Only the final transaction contains the payout outputs. Earlier
        // generator transactions consolidate funds back to the wallet.
        const kind = pending.type;
        if (reservePayout) {
          if (kind === 'final') {
            submissionStarted = true;
            await reservePayout(pending.id, sink);
          } else if (kind !== 'batch') {
            throw new Error('Unrecognized payout transaction type');
          }
        }
        submissionStarted = true;
        for (const entry of pending.getUtxoEntries() as unknown[]) {
          this.spentInputs.set(this.outpointKey(this.mapUtxoEntry(entry)), Date.now() + TRANSIENT_TRACKING_MS);
        }
        const txId = await pending.submit(this.rpc);
        if (kind === 'final') payoutSubmitted = true;
        txIds.push(txId);
        totalFees += pending.feeAmount;

        if (!reservePayout) {
          this.transactionAnchors.set(txId, { hash: sink, expiresAt: Date.now() + TRANSIENT_TRACKING_MS });
        }
        logger.info(`Transaction submitted (txId: ${txId})`);
      }

      if (reservePayout && !payoutSubmitted) {
        return { success: false, error: 'No final payout transaction generated' };
      }

      if (txIds.length === 0) {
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

      return { success: false, error: message, submissionStarted };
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

  async getTransactionStatus(txId: string): Promise<TransactionStatus> {
    const info = await this.getTransactionInfo(txId);
    return info?.status ?? TransactionStatus.NOT_FOUND;
  }

  async getTransactionInfo(txId: string, confirmationAnchor?: string): Promise<TransactionInfo | null> {
    if (!/^[a-f0-9]{64}$/i.test(txId)) return null;

    const transient = this.transactionAnchors.get(txId);
    const anchor = confirmationAnchor ??
      (transient && transient.expiresAt > Date.now() ? transient.hash : undefined);
    if (!anchor) {
      try {
        await this.rpc.getMempoolEntry({ transactionId: txId, includeOrphanPool: false, filterTransactionPool: false });
        return { txId, status: TransactionStatus.PENDING };
      } catch {
        return { txId, status: TransactionStatus.NOT_FOUND };
      }
    }

    const now = Date.now();
    for (const [key, scan] of this.confirmationScans) {
      if (scan.expiresAt <= now) this.confirmationScans.delete(key);
    }
    // A changed durable anchor must never reuse another scan's progress.
    const scanKey = `${txId}:${anchor}`;
    const existing = this.confirmationScans.get(scanKey);
    // Do not evict in-progress scans when a large ordered batch is polled.
    // Repeated LRU eviction would make every poll rescan the same prefixes.
    if (!existing && this.confirmationScans.size >= MAX_CONFIRMATION_SCANS) {
      return { txId, status: TransactionStatus.PENDING };
    }
    let startHash = existing?.cursor ?? anchor;

    try {
      for (let page = 0; page < MAX_CHAIN_PAGES; page++) {
        const view: IGetVirtualChainFromBlockResponse = await this.rpc.getVirtualChainFromBlock({
          startHash,
          includeAcceptedTransactionIds: true,
          minConfirmationCount: confirmationAnchor ? PAYOUT_CONFIRMATIONS : undefined,
        });
        // The RPC proves that a continuation is still on the selected chain.
        // If it was removed, restart from the durable anchor on the next poll
        // instead of skipping any acceptance on the replacement prefix.
        if (startHash !== anchor && view.removedChainBlockHashes.length > 0) {
          this.confirmationScans.delete(scanKey);
          return { txId, status: TransactionStatus.PENDING };
        }
        const accepted = view.acceptedTransactionIds.find(ids => ids.acceptedTransactionIds.includes(txId));
        if (accepted) {
          const { block } = await this.rpc.getBlock({
            hash: accepted.acceptingBlockHash,
            includeTransactions: false,
          });
          this.confirmationScans.delete(scanKey);
          return {
            txId,
            status: TransactionStatus.CONFIRMED,
            blockHash: accepted.acceptingBlockHash,
            blockDaaScore: block.header.daaScore,
          };
        }
        const next = view.addedChainBlockHashes.at(-1);
        if (!next || next === startHash) {
          // Caught up without acceptance. Release this slot so other batches
          // can advance, rather than pinning capacity with unresolved payments.
          this.confirmationScans.delete(scanKey);
          return { txId, status: TransactionStatus.PENDING };
        }
        startHash = next;
      }
    } catch (error) {
      logger.warn(`Cannot read acceptance for ${txId}: ${getErrorMessage(error)}`);
      this.confirmationScans.delete(scanKey);
      return { txId, status: TransactionStatus.PENDING };
    }

    if (startHash !== anchor) {
      // Only scans that exhausted the work budget retain a slot. Expiry or a
      // process restart safely rescans the persisted anchor without releasing funds.
      this.confirmationScans.delete(scanKey);
      // Concurrent fresh callers may have filled the last slot during the RPCs.
      if (this.confirmationScans.size < MAX_CONFIRMATION_SCANS) {
        this.confirmationScans.set(scanKey, {
          cursor: startHash,
          expiresAt: Date.now() + CONFIRMATION_SCAN_IDLE_MS,
        });
      }
    }
    // A missing or unreadable transaction is not evidence of failure.
    return { txId, status: TransactionStatus.PENDING };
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

  private outpointKey(utxo: Utxo): string {
    return `${utxo.txId}:${String(utxo.outputIndex)}`;
  }

  private isSpent(utxo: Utxo): boolean {
    return (this.spentInputs.get(this.outpointKey(utxo)) ?? 0) > Date.now();
  }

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
