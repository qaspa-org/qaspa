/**
 * Wallet Service
 *
 * High-level wallet operations with retry logic and metrics.
 */

import type {
  BeforePayoutSubmit,
  Wallet,
  BeforePaymentSubmission,
  TransactionOutput,
  TransactionResult,
  WalletConfig,
  TransactionInfo,
} from '../domain/wallet.interface';
import { TransactionStatus } from '../domain/wallet.interface';
import { poolMetrics } from '../../monitoring/metrics';
import logger from '../../utils/logger';

// =============================================================================
// TYPES
// =============================================================================

export interface PayoutBatch {
  outputs: TransactionOutput[];
  totalAmount: bigint;
}

export interface BatchPayoutResult {
  success: boolean;
  successfulPayouts: number;
  failedPayouts: number;
  txIds: string[];
  errors: string[];
  totalPaid: bigint;
  totalFees: bigint;
}

// =============================================================================
// WALLET SERVICE
// =============================================================================

export class WalletService {
  constructor(
    private readonly wallet: Wallet,
    private readonly config: WalletConfig
  ) {}

  /**
   * Check if wallet has sufficient balance for payouts
   */
  async hasSufficientBalance(requiredAmount: bigint): Promise<boolean> {
    const balance = await this.wallet.getSpendableBalance();
    const minBalance = this.config.minPoolBalance;

    // Need enough for payouts + minimum pool balance
    return balance >= requiredAmount + minBalance;
  }

  /**
   * Get available balance for payouts (total - minPoolBalance)
   */
  async getAvailableForPayouts(): Promise<bigint> {
    const balance = await this.wallet.getSpendableBalance();
    const minBalance = this.config.minPoolBalance;

    if (balance <= minBalance) {
      return 0n;
    }

    return balance - minBalance;
  }

  /** A lost submission response must not trigger a new transfer. */
  async sendReservedPayout(
    outputs: TransactionOutput[],
    beforeSubmit: BeforePayoutSubmit
  ): Promise<TransactionResult> {
    return this.wallet.sendTransaction(outputs, 0n, beforeSubmit);
  }

  async getPayoutConfirmation(txId: string, broadcastAnchor: string): ReturnType<Wallet['getPayoutConfirmation']> {
    return this.wallet.getPayoutConfirmation(txId, broadcastAnchor);
  }

  /**
   * Send payout with retry logic
   */
  async sendPayoutWithRetry(
    outputs: TransactionOutput[],
    maxRetries?: number,
    beforePaymentSubmission?: BeforePaymentSubmission
  ): Promise<TransactionResult> {
    const retries = maxRetries ?? this.config.maxRetries;
    let lastError: string | undefined;

    for (let attempt = 0; attempt <= retries; attempt++) {
      if (attempt > 0) {
        logger.info(`Retrying payout (attempt ${String(attempt + 1)}/${String(retries + 1)})`);
        await this.delay(this.config.retryDelayMs * Math.pow(2, attempt - 1));
      }

      const result = await this.wallet.sendTransaction(outputs, 0n, beforePaymentSubmission);

      if (result.success || result.submissionStarted) {
        return result;
      }

      lastError = result.error;
      logger.warn(`Payout attempt failed: ${result.error ?? 'Unknown error'}`);

      // Don't retry on certain errors
      if (this.isNonRetryableError(result.error)) {
        logger.error(`Non-retryable error, aborting: ${result.error ?? 'Unknown'}`);
        return result;
      }
    }

    return {
      success: false,
      error: `Max retries exceeded. Last error: ${lastError ?? 'Unknown'}`,
    };
  }

  /**
   * Process batch payouts
   *
   * Splits outputs into batches based on maxOutputsPerTx
   */
  async processBatchPayouts(
    outputs: TransactionOutput[]
  ): Promise<BatchPayoutResult> {
    const result: BatchPayoutResult = {
      success: true,
      successfulPayouts: 0,
      failedPayouts: 0,
      txIds: [],
      errors: [],
      totalPaid: 0n,
      totalFees: 0n,
    };

    // Split into batches
    const batches = this.splitIntoBatches(outputs);
    logger.info(`Processing ${String(batches.length)} payout batches (${String(outputs.length)} total outputs)`);

    for (let i = 0; i < batches.length; i++) {
      const batch = batches[i];
      logger.info(`Processing batch ${String(i + 1)}/${String(batches.length)} (${String(batch.outputs.length)} outputs, ${batch.totalAmount.toString()} sompi)`);

      const txResult = await this.sendPayoutWithRetry(batch.outputs);

      if (txResult.success && txResult.txIds) {
        result.successfulPayouts += batch.outputs.length;
        result.txIds.push(...txResult.txIds);
        result.totalPaid += batch.totalAmount;
        result.totalFees += txResult.feesPaid ?? 0n;
      } else {
        result.success = false;
        result.failedPayouts += batch.outputs.length;
        result.errors.push(txResult.error ?? 'Unknown error');
      }
    }

    // Update metrics
    // Note: Number() may lose precision for values > Number.MAX_SAFE_INTEGER (9 quadrillion sompi)
    // This is acceptable for metrics as it represents ~90M QAS which exceeds any realistic payout
    if (result.successfulPayouts > 0) {
      poolMetrics.payoutsProcessed.labels({ status: 'success' }).inc(result.successfulPayouts);
      poolMetrics.payoutAmountTotal.inc(Number(result.totalPaid));
    }
    if (result.failedPayouts > 0) {
      poolMetrics.payoutsProcessed.labels({ status: 'failed' }).inc(result.failedPayouts);
    }

    return result;
  }

  /**
   * Update wallet balance metric
   */
  async updateBalanceMetric(): Promise<void> {
    try {
      const balance = await this.wallet.getBalance();
      poolMetrics.walletBalance.set(Number(balance));
    } catch (error) {
      logger.error(`Failed to update balance metric: ${String(error)}`);
    }
  }

  /**
   * Get wallet address
   */
  getAddress(): string {
    return this.wallet.getAddress();
  }

  /**
   * Get current balance
   */
  async getBalance(): Promise<bigint> {
    return this.wallet.getBalance();
  }

  /**
   * Get spendable balance
   */
  async getSpendableBalance(): Promise<bigint> {
    return this.wallet.getSpendableBalance();
  }

  /**
   * Get transaction status
   */
  async getTransactionStatus(txId: string): Promise<TransactionStatus> {
    return this.wallet.getTransactionStatus(txId);
  }

  /**
   * Get detailed transaction info
   */
  async getTransactionInfo(txId: string): Promise<TransactionInfo | null> {
    return this.wallet.getTransactionInfo(txId);
  }

  // ===========================================================================
  // PRIVATE METHODS
  // ===========================================================================

  private splitIntoBatches(outputs: TransactionOutput[]): PayoutBatch[] {
    const batches: PayoutBatch[] = [];
    const maxPerTx = this.config.maxOutputsPerTx;

    for (let i = 0; i < outputs.length; i += maxPerTx) {
      const batchOutputs = outputs.slice(i, i + maxPerTx);
      const totalAmount = batchOutputs.reduce((sum, o) => sum + o.amount, 0n);

      batches.push({
        outputs: batchOutputs,
        totalAmount,
      });
    }

    return batches;
  }

  private isNonRetryableError(error?: string): boolean {
    if (!error) return false;

    const nonRetryablePatterns = [
      'insufficient balance',
      'insufficient funds',
      'invalid address',
      'dust output',
      'all outputs are dust',
      'no outputs provided',
    ];

    const lowerError = error.toLowerCase();
    return nonRetryablePatterns.some((pattern) => lowerError.includes(pattern));
  }

  private delay(ms: number): Promise<void> {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }
}

// =============================================================================
// FACTORY
// =============================================================================

/**
 * Create wallet service
 */
export function createWalletService(
  wallet: Wallet,
  config: WalletConfig
): WalletService {
  return new WalletService(wallet, config);
}
