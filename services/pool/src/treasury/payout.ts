/**
 * Payout Processor
 *
 * Handles periodic payout processing for stealth and regular addresses.
 * Uses the Wallet module for transaction creation and broadcasting.
 */

import { randomUUID } from 'node:crypto';
import { Mutex } from 'async-mutex';
import type { NetworkAdapter, TransactionOutput } from '../network/types';
import { getErrorMessage } from '../utils/errors';
import type { Config } from '../config/schema';
import type { WalletService } from '../wallet';
import { TransactionStatus } from '../wallet';
import type { TransactionOutput as WalletTxOutput } from '../wallet/domain/wallet.interface';
import { createStealthOutput } from '../stealth/output';
import {
  createStealthPayout,
  confirmStealthPayout,
  markPayoutBroadcasting,
  failStealthPayout,
  getPendingStealthPayouts,
  getBroadcastingPayouts,
  lockMinersForPayout,
  unlockMiners,
  cleanupStaleLocks,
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
  /** Maximum retries for failed payouts */
  maxRetries: number;
  /** Timeout for stuck transactions (ms) */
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
        // Cleanup stale locks from previous crashes
        await cleanupStaleLocks();

        const claimToken = randomUUID();
        try {
          const lockedMiners = await lockMinersForPayout(this.payoutConfig.minPayoutAmount, claimToken);
          if (lockedMiners.length === 0) {
            logger.debug('No eligible miners could be claimed for payout');
            return;
          }

          logger.info(`Processing stealth payouts for ${String(lockedMiners.length)} locked miners`);
          // Process in batches
          const batches = groupPayouts(
            lockedMiners.map((m) => ({ minerId: m.minerId, amount: m.balance })),
            {
              maxOutputsPerTx: this.payoutConfig.maxOutputsPerTx,
              maxAmountPerTx: this.payoutConfig.maxAmountPerTx,
              baseFee: 10000n, // 0.0001 QAS
              feePerOutput: 1000n, // 0.00001 QAS per output
            }
          );

          for (const batch of batches) {
            await this.processBatch(batch, lockedMiners, claimToken);
          }
        } finally {
          // Always unlock miners (even on error)
          await unlockMiners(claimToken);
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
    allMiners: StealthMiner[],
    claimToken: string
  ): Promise<void> {
    // Check balance BEFORE creating payout records to avoid race condition
    if (this.walletService) {
      const hasFunds = await this.walletService.hasSufficientBalance(batch.totalAmount);
      if (!hasFunds) {
        const balance = await this.walletService.getSpendableBalance();
        logger.warn(
          `Insufficient balance for batch, skipping (need: ${batch.totalAmount.toString()}, have: ${balance.toString()})`
        );
        return;
      }
    }

    const outputs: TransactionOutput[] = [];
    const payoutRecords: Array<{ payoutId: number; outputIndex: number; minerId: string }> = [];

    // Create stealth outputs for each miner in batch
    for (const payout of batch.payouts) {
      const miner = allMiners.find((m) => m.minerId === payout.minerId);
      if (!miner) {
        logger.warn(`Miner not found for payout, skipping (minerId: ${payout.minerId}, amount: ${payout.amount.toString()})`);
        continue;
      }

      try {
        const stealthOutput = createStealthOutput(miner.stealthAddress, payout.amount);

        // Create payout record in database
        const payoutId = await createStealthPayout(
          miner.minerId,
          miner.workerName,
          payout.amount,
          stealthOutput.ephemeral,
          claimToken
        );
        if (payoutId === null) continue;

        outputs.push({
          amount: stealthOutput.amount,
          scriptPublicKey: stealthOutput.scriptPublicKey,
        });

        payoutRecords.push({
          payoutId,
          outputIndex: outputs.length - 1,
          minerId: miner.minerId,
        });
      } catch (error) {
        const errorMsg = getErrorMessage(error);
        logger.error(`Failed to create stealth output for ${miner.minerId}: ${errorMsg}`);
      }
    }

    if (outputs.length === 0) {
      logger.warn('No outputs created for batch');
      return;
    }

    // Create and broadcast transaction
    const result = await this.createAndBroadcastTransaction(outputs);

    if (result.success && result.transactionId) {
      logger.info(
        `Payout batch broadcast successfully (txId: ${result.transactionId}, outputs: ${String(outputs.length)}, total: ${batch.totalAmount.toString()})`
      );

      // Mark payouts as broadcasting with transaction ID
      for (const record of payoutRecords) {
        try {
          await markPayoutBroadcasting(
            record.payoutId,
            result.transactionId,
            record.outputIndex
          );
          logger.debug(`Payout marked as broadcasting (id: ${String(record.payoutId)}, txId: ${result.transactionId})`);
        } catch (error) {
          const errMsg = getErrorMessage(error);
          logger.error(`Failed to mark payout as broadcasting (id: ${String(record.payoutId)}): ${errMsg}`);
        }
      }
    } else {
      logger.error(`Payout batch broadcast failed: ${result.error ?? 'Unknown error'}`);

      // Mark payouts as failed
      for (const record of payoutRecords) {
        await failStealthPayout(record.payoutId, result.error ?? 'Broadcast failed');
      }
    }
  }

  /**
   * Check for confirmed transactions
   */
  private async checkConfirmations(): Promise<void> {
    // Skip if wallet service not available
    if (!this.walletService) {
      return;
    }

    try {
      const broadcasting = await getBroadcastingPayouts(50);

      if (broadcasting.length === 0) {
        return;
      }

      logger.debug(`Checking payout confirmations (count: ${String(broadcasting.length)})`);

      for (const payout of broadcasting) {
        if (!payout.transactionId) {
          continue;
        }

        try {
          // Check transaction status via wallet service
          const status = await this.walletService.getTransactionStatus(payout.transactionId);

          if (status === TransactionStatus.CONFIRMED) {
            // Get detailed info for block data
            const txInfo = await this.walletService.getTransactionInfo(payout.transactionId);

            await confirmStealthPayout(
              payout.id,
              payout.transactionId,
              payout.outputIndex ?? 0,
              txInfo?.blockHash ?? '',
              txInfo?.blockDaaScore ?? 0n
            );

            logger.info(`Payout confirmed (id: ${String(payout.id)}, txId: ${payout.transactionId})`);
          } else if (status === TransactionStatus.FAILED) {
            await failStealthPayout(payout.id, 'Transaction failed');
            logger.warn(`Payout transaction failed (id: ${String(payout.id)}, txId: ${payout.transactionId})`);
          } else if (status === TransactionStatus.NOT_FOUND) {
            // Check for timeout - transaction not found after payoutTimeoutMs
            const ageMs = Date.now() - payout.createdAt.getTime();
            if (ageMs > this.payoutConfig.payoutTimeoutMs) {
              await failStealthPayout(payout.id, 'Transaction timeout - not found in mempool');
              logger.warn(`Payout timeout (id: ${String(payout.id)}, txId: ${payout.transactionId}, age: ${String(Math.round(ageMs / 1000))}s)`);
            }
          }
          // TransactionStatus.PENDING - still waiting, do nothing
        } catch (error) {
          const errMsg = getErrorMessage(error);
          logger.error(`Failed to check payout confirmation (id: ${String(payout.id)}): ${errMsg}`);
        }
      }
    } catch (error) {
      const errorMsg = getErrorMessage(error);
      logger.error(`Confirmation check failed: ${errorMsg}`);
    }
  }

  /**
   * Create and broadcast payout transaction using wallet service
   */
  private async createAndBroadcastTransaction(
    outputs: TransactionOutput[]
  ): Promise<PayoutResult> {
    // Check if wallet service is available
    if (!this.walletService) {
      logger.warn('Wallet service not configured - payouts disabled');
      return {
        success: false,
        error: 'Wallet service not configured',
      };
    }

    try {
      // Convert to wallet transaction outputs
      // Extract script from scriptPublicKey object
      const walletOutputs: WalletTxOutput[] = outputs.map((output) => {
        const scriptHex = output.scriptPublicKey.script;

        if (!scriptHex) {
          logger.warn('Empty scriptPublicKey in payout output');
        }

        return {
          address: '', // Stealth outputs use scriptPublicKey directly
          amount: output.amount,
          isStealth: true,
          scriptPublicKey: scriptHex,
        };
      });

      // Check sufficient balance
      const totalAmount = walletOutputs.reduce((sum, o) => sum + o.amount, 0n);
      const hasFunds = await this.walletService.hasSufficientBalance(totalAmount);

      if (!hasFunds) {
        const balance = await this.walletService.getSpendableBalance();
        logger.error(
          `Insufficient funds for payout (need: ${totalAmount.toString()}, have: ${balance.toString()})`
        );
        return {
          success: false,
          error: `Insufficient funds: need ${totalAmount.toString()}, have ${balance.toString()}`,
        };
      }

      // Send transaction with retry
      const result = await this.walletService.sendPayoutWithRetry(
        walletOutputs,
        this.payoutConfig.maxRetries
      );

      if (result.success && result.txId) {
        // Update metrics
        poolMetrics.payoutsProcessed.labels({ status: 'success' }).inc(outputs.length);
        poolMetrics.payoutAmountTotal.inc(Number(totalAmount));

        return {
          success: true,
          transactionId: result.txId,
        };
      }

      poolMetrics.payoutsProcessed.labels({ status: 'failed' }).inc(outputs.length);

      return {
        success: false,
        error: result.error ?? 'Transaction failed',
      };
    } catch (error) {
      const errorMsg = getErrorMessage(error);
      logger.error(`Transaction creation failed: ${errorMsg}`);

      poolMetrics.payoutsProcessed.labels({ status: 'failed' }).inc(outputs.length);

      return {
        success: false,
        error: errorMsg,
      };
    }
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
    maxRetries: config.payout.maxRetries,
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
