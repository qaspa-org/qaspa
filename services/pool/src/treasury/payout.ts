/**
 * Payout Processor
 *
 * Handles periodic payout processing for stealth and regular addresses.
 * Uses the Wallet module for transaction creation and broadcasting.
 */

import { Mutex } from 'async-mutex';
import type { NetworkAdapter } from '../network/types';
import { getErrorMessage } from '../utils/errors';
import type { Config } from '../config/schema';
import type { WalletService } from '../wallet';
import type { TransactionOutput as WalletTxOutput } from '../wallet/domain/wallet.interface';
import { DUST_THRESHOLD } from '../wallet/application/utxo-selector';
import { createStealthOutput } from '../stealth/output';
import {
  getStealthMinersWithBalance,
  reserveStealthPayouts,
  confirmStealthPayouts,
  getPendingStealthPayouts,
  getBroadcastingPayouts,
  type PayoutReservation,
  type StealthMiner,
  type StealthPayoutRecord,
} from '../stealth/repository';
import { poolMetrics } from '../monitoring/metrics';
import logger from '../utils/logger';

// =============================================================================
// TYPES
// =============================================================================

export interface PayoutConfig {
  /** Minimum balance for payout (in sompi) */
  minPayoutAmount: bigint;
  /** Maximum amount per transaction (in sompi) */
  maxAmountPerTx: bigint;
  /** Maximum outputs per transaction */
  maxOutputsPerTx: number;
  /** Payout processing interval (ms) */
  payoutIntervalMs: number;
  /** Confirmation check interval (ms) */
  confirmationIntervalMs: number;
  /** Age at which unresolved transactions are reported (ms) */
  payoutTimeoutMs: number;
}

export interface BatchConfig {
  maxOutputsPerTx: number;
  maxAmountPerTx: bigint;
  baseFee: bigint;
  feePerOutput: bigint;
}

export interface PayoutBatch {
  payouts: Array<{ minerId: string; amount: bigint }>;
  totalAmount: bigint;
  estimatedFee: bigint;
}

export interface PayoutResult {
  success: boolean;
  transactionId?: string;
  error?: string;
}

// =============================================================================
// PAYOUT PROCESSOR
// =============================================================================

export class PayoutProcessor {
  private readonly payoutMutex = new Mutex();
  private readonly confirmationMutex = new Mutex();
  private payoutTimer: ReturnType<typeof setInterval> | null = null;
  private confirmationTimer: ReturnType<typeof setInterval> | null = null;

  constructor(
    private readonly network: NetworkAdapter,
    private readonly config: Config,
    private readonly payoutConfig: PayoutConfig,
    private readonly walletService?: WalletService
  ) {}

  /**
   * Start periodic payout processing
   */
  start(): void {
    logger.info(
      `Starting payout processor (minPayout: ${this.payoutConfig.minPayoutAmount.toString()}, interval: ${String(this.payoutConfig.payoutIntervalMs)}ms)`
    );

    // Start payout processing timer
    this.payoutTimer = setInterval(() => {
      void this.processPayouts();
    }, this.payoutConfig.payoutIntervalMs);

    // Start confirmation check timer
    this.confirmationTimer = setInterval(() => {
      void this.checkConfirmations();
    }, this.payoutConfig.confirmationIntervalMs);
  }

  /**
   * Stop payout processing
   */
  stop(): void {
    if (this.payoutTimer) {
      clearInterval(this.payoutTimer);
      this.payoutTimer = null;
    }
    if (this.confirmationTimer) {
      clearInterval(this.confirmationTimer);
      this.confirmationTimer = null;
    }
    logger.info('Payout processor stopped');
  }

  /**
   * Process pending stealth payouts
   */
  async processPayouts(): Promise<void> {
    // Skip if already processing (non-blocking check)
    if (this.payoutMutex.isLocked()) {
      logger.debug('Payout processing already in progress, skipping');
      return;
    }

    // Mutex guarantees only one execution at a time
    await this.payoutMutex.runExclusive(async () => {
      try {
        const minimum = this.payoutConfig.minPayoutAmount;
        const miners = await getStealthMinersWithBalance(minimum > DUST_THRESHOLD ? minimum : DUST_THRESHOLD);
        const batches = groupPayouts(
          miners.map((miner) => ({ minerId: miner.minerId, amount: miner.balance })),
          {
            maxOutputsPerTx: this.payoutConfig.maxOutputsPerTx,
            maxAmountPerTx: this.payoutConfig.maxAmountPerTx,
            baseFee: 10000n,
            feePerOutput: 1000n,
          }
        );
        const minersById = new Map(miners.map((miner) => [miner.minerId, miner]));
        for (const batch of batches) {
          await this.processBatch(batch, minersById);
        }
      } catch (error) {
        const errorMsg = getErrorMessage(error);
        logger.error(`Payout processing failed: ${errorMsg}`);
      }
    });
  }

  /**
   * Process a single batch of payouts
   */
  private async processBatch(
    batch: PayoutBatch,
    miners: Map<string, StealthMiner>
  ): Promise<void> {
    const wallet = this.walletService;
    if (!wallet || !await wallet.hasSufficientBalance(batch.totalAmount)) {
      logger.warn('Wallet unavailable or insufficient balance for payout batch');
      return;
    }

    const outputs: WalletTxOutput[] = [];
    const reservations: PayoutReservation[] = [];
    for (const payout of batch.payouts) {
      const miner = miners.get(payout.minerId);
      if (!miner) continue;

      try {
        const output = createStealthOutput(miner.stealthAddress, payout.amount);
        outputs.push({
          address: '',
          amount: output.amount,
          isStealth: true,
          scriptPublicKey: output.scriptPublicKey.script,
        });
        reservations.push({
          minerId: miner.minerId,
          workerName: miner.workerName,
          amount: output.amount,
          ephemeral: output.ephemeral,
        });
      } catch (error) {
        logger.error(`Failed to create stealth output for ${miner.minerId}: ${getErrorMessage(error)}`);
      }
    }
    if (outputs.length === 0) return;

    const result = await wallet.sendReservedPayout(outputs, (txId, anchor) =>
      reserveStealthPayouts(reservations, txId, anchor)
    );
    if (result.success && result.txId) {
      poolMetrics.payoutsProcessed.labels({ status: 'success' }).inc(outputs.length);
      poolMetrics.payoutAmountTotal.inc(Number(outputs.reduce((sum, output) => sum + output.amount, 0n)));
      logger.info(`Payout batch submitted (txId: ${result.txId}, outputs: ${String(outputs.length)})`);
    } else {
      // The reservation may already exist even if submission did not return an ID.
      poolMetrics.payoutsProcessed.labels({ status: 'failed' }).inc(outputs.length);
      logger.error(`Payout submission did not complete: ${result.error ?? 'Unknown error'}`);
    }
  }

  private async checkConfirmations(): Promise<void> {
    const wallet = this.walletService;
    if (!wallet || this.confirmationMutex.isLocked()) return;

    await this.confirmationMutex.runExclusive(async () => {
      try {
        for (const payout of await getBroadcastingPayouts()) {
          try {
            const confirmation = await wallet.getPayoutConfirmation(payout.transactionId, payout.broadcastAnchor);
            if (confirmation) {
              await confirmStealthPayouts(
                payout.transactionId,
                payout.broadcastAnchor,
                confirmation.blockHash,
                confirmation.blockDaaScore
              );
              logger.info(`Payout batch confirmed (txId: ${payout.transactionId})`);
            } else if (Date.now() - payout.createdAt.getTime() > this.payoutConfig.payoutTimeoutMs) {
              logger.warn(`Payout still reserved, transaction acceptance unknown (txId: ${payout.transactionId})`);
            }
          } catch (error) {
            logger.error(`Payout confirmation failed (txId: ${payout.transactionId}): ${getErrorMessage(error)}`);
          }
        }
      } catch (error) {
        logger.error(`Confirmation check failed: ${getErrorMessage(error)}`);
      }
    });
  }

  /**
   * Manually trigger payout processing
   */
  async triggerPayout(): Promise<void> {
    await this.processPayouts();
  }

  /**
   * Get pending payouts
   */
  async getPendingPayouts(): Promise<StealthPayoutRecord[]> {
    return getPendingStealthPayouts();
  }
}

// =============================================================================
// PAYOUT BATCHER UTILITIES
// =============================================================================

/**
 * Estimate fee for a batch
 */
function estimateBatchFee(batch: PayoutBatch, config: BatchConfig): bigint {
  const outputFee = BigInt(batch.payouts.length) * config.feePerOutput;
  return config.baseFee + outputFee;
}

/**
 * Group payouts by optimal transaction size
 */
export function groupPayouts(
  payouts: Array<{ minerId: string; amount: bigint }>,
  config: BatchConfig
): PayoutBatch[] {
  const batches: PayoutBatch[] = [];

  // Sort by amount descending (prioritize larger payouts)
  const sorted = [...payouts].sort((a, b) => (a.amount > b.amount ? -1 : 1));

  let currentBatch: PayoutBatch = {
    payouts: [],
    totalAmount: 0n,
    estimatedFee: 0n,
  };

  for (const payout of sorted) {
    // Check if adding this payout exceeds limits
    const newOutputCount = currentBatch.payouts.length + 1;
    const newTotalAmount = currentBatch.totalAmount + payout.amount;

    const wouldExceedOutputs = newOutputCount > config.maxOutputsPerTx;
    const wouldExceedAmount = newTotalAmount > config.maxAmountPerTx;

    if (wouldExceedOutputs || wouldExceedAmount) {
      // Save current batch if not empty
      if (currentBatch.payouts.length > 0) {
        currentBatch.estimatedFee = estimateBatchFee(currentBatch, config);
        batches.push(currentBatch);
      }

      // Start new batch
      currentBatch = {
        payouts: [],
        totalAmount: 0n,
        estimatedFee: 0n,
      };
    }

    currentBatch.payouts.push(payout);
    currentBatch.totalAmount += payout.amount;
  }

  // Don't forget last batch
  if (currentBatch.payouts.length > 0) {
    currentBatch.estimatedFee = estimateBatchFee(currentBatch, config);
    batches.push(currentBatch);
  }

  return batches;
}

/**
 * Calculate optimal batch size based on pool hashrate
 */
export function getOptimalBatchSize(
  poolHashrate: number,
  _avgBlockReward: bigint
): number {
  // Higher hashrate = more frequent blocks = can do smaller batches
  // Lower hashrate = less frequent = need larger batches for efficiency

  // Rough estimate: aim for reasonable batch size
  if (poolHashrate < 1e9) {
    // < 1 GH/s - small pool
    return 50;
  } else if (poolHashrate < 1e12) {
    // < 1 TH/s - medium pool
    return 30;
  } else {
    // >= 1 TH/s - large pool
    return 20;
  }
}

// =============================================================================
// FACTORY
// =============================================================================

/**
 * Create default payout configuration
 */
export function createDefaultPayoutConfig(config: Config): PayoutConfig {
  return {
    minPayoutAmount: BigInt(config.payout.minPayoutAmount),
    maxAmountPerTx: BigInt(config.payout.maxAmountPerTx),
    maxOutputsPerTx: config.wallet.maxOutputsPerTx,
    payoutIntervalMs: config.payout.payoutIntervalMs,
    confirmationIntervalMs: config.payout.confirmationIntervalMs,
    payoutTimeoutMs: config.payout.payoutTimeoutMs,
  };
}

/**
 * Create payout processor
 */
export function createPayoutProcessor(
  network: NetworkAdapter,
  config: Config,
  payoutConfig?: Partial<PayoutConfig>,
  walletService?: WalletService
): PayoutProcessor {
  const defaults = createDefaultPayoutConfig(config);
  const mergedConfig: PayoutConfig = { ...defaults, ...payoutConfig };

  return new PayoutProcessor(network, config, mergedConfig, walletService);
}
