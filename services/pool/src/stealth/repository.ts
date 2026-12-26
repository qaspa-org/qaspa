/**
 * Stealth Repository
 *
 * CRUD operations for stealth miners and payouts using Prisma ORM.
 */

import type { Miner } from '@prisma/client';
import { prisma } from '../core/infrastructure';
import type { StealthAddress, StealthPrefix } from './address';
import { encodeStealthAddress } from './address';
import type { EphemeralOutput } from './output';
import logger from '../utils/logger';

// =============================================================================
// NETWORK CONFIGURATION
// =============================================================================

let stealthPrefix: StealthPrefix = 'qs';

/**
 * Initialize repository with network settings
 * Must be called before using stealth miner functions
 */
export function initStealthRepository(networkId: 'mainnet' | 'testnet' | 'devnet'): void {
  stealthPrefix = networkId === 'testnet' ? 'qstest' : 'qs';
  logger.info(`Stealth repository initialized (network: ${networkId}, prefix: ${stealthPrefix})`);
}

/**
 * Get current stealth prefix
 */
export function getStealthPrefix(): StealthPrefix {
  return stealthPrefix;
}

// =============================================================================
// TYPES
// =============================================================================

export interface StealthMiner {
  minerId: string;
  workerName: string;
  stealthAddress: StealthAddress;
  balance: bigint;
  totalPaid: bigint;
  totalEarned: bigint;
  firstSeenAt: Date;
  lastShareAt: Date | null;
}

export interface StealthPayoutRecord {
  id: number;
  minerId: string;
  workerName: string | null;
  amount: bigint;
  ephemeralPubkey: Uint8Array;
  viewTag: number;
  destinationPubkey: Uint8Array;
  transactionId: string | null;
  outputIndex: number | null;
  blockHash: string | null;
  blockDaaScore: bigint | null;
  status: StealthPayoutStatus;
  errorMessage: string | null;
  retryCount: number;
  createdAt: Date;
  confirmedAt: Date | null;
}

export type StealthPayoutStatus = 'PENDING' | 'BROADCASTING' | 'CONFIRMED' | 'FAILED';

export interface MinerBalanceUpdate {
  minerId: string;
  amountDelta: bigint;
  earnedDelta?: bigint;
}

// =============================================================================
// MINERS
// =============================================================================

/**
 * Register or update stealth miner
 */
export async function upsertStealthMiner(
  minerId: string,
  workerName: string,
  stealthAddress: StealthAddress
): Promise<void> {
  await prisma.miner.upsert({
    where: { minerId },
    create: {
      minerId,
      workerName,
      balance: 0n,
      isStealth: true,
      stealthScanPubkey: Buffer.from(stealthAddress.scanPubkey),
      stealthSpendPubkey: Buffer.from(stealthAddress.spendPubkey),
    },
    update: {
      workerName,
      isStealth: true,
      stealthScanPubkey: Buffer.from(stealthAddress.scanPubkey),
      stealthSpendPubkey: Buffer.from(stealthAddress.spendPubkey),
      lastShareAt: new Date(),
    },
  });

  logger.debug(`Upserted stealth miner (minerId: ${minerId}, worker: ${workerName})`);
}

/**
 * Register or update regular (non-stealth) miner
 */
export async function upsertRegularMiner(
  minerId: string,
  workerName: string,
  payoutAddress: string
): Promise<void> {
  await prisma.miner.upsert({
    where: { minerId },
    create: {
      minerId,
      workerName,
      balance: 0n,
      isStealth: false,
      payoutAddress,
    },
    update: {
      workerName,
      payoutAddress,
      lastShareAt: new Date(),
    },
  });

  logger.debug(`Upserted regular miner (minerId: ${minerId}, worker: ${workerName})`);
}

/**
 * Get stealth miner by ID
 */
export async function getStealthMiner(minerId: string): Promise<StealthMiner | null> {
  const miner = await prisma.miner.findUnique({
    where: { minerId },
  });

  if (!miner || !miner.isStealth || !miner.stealthScanPubkey || !miner.stealthSpendPubkey) {
    return null;
  }

  // Reconstruct stealth address
  const stealthAddress: StealthAddress = {
    prefix: stealthPrefix,
    scanPubkey: new Uint8Array(miner.stealthScanPubkey),
    spendPubkey: new Uint8Array(miner.stealthSpendPubkey),
    encoded: encodeStealthAddress(
      stealthPrefix,
      new Uint8Array(miner.stealthScanPubkey),
      new Uint8Array(miner.stealthSpendPubkey)
    ),
  };

  return {
    minerId: miner.minerId,
    workerName: miner.workerName ?? '',
    stealthAddress,
    balance: miner.balance,
    totalPaid: miner.totalPaid,
    totalEarned: miner.totalEarned,
    firstSeenAt: miner.firstSeenAt,
    lastShareAt: miner.lastShareAt,
  };
}

/**
 * Get stealth miners with balance above threshold
 */
export async function getStealthMinersWithBalance(
  minBalance: bigint
): Promise<StealthMiner[]> {
  const miners = await prisma.miner.findMany({
    where: {
      isStealth: true,
      balance: { gte: minBalance },
    },
    orderBy: { balance: 'desc' },
  });

  return mapStealthMiners(miners);
}

function mapStealthMiners(miners: Miner[]): StealthMiner[] {
  return miners.flatMap((miner) => {
    if (miner.stealthScanPubkey === null || miner.stealthSpendPubkey === null) return [];

    const scanPubkey = new Uint8Array(miner.stealthScanPubkey);
    const spendPubkey = new Uint8Array(miner.stealthSpendPubkey);
    return [{
      minerId: miner.minerId,
      workerName: miner.workerName ?? '',
      stealthAddress: {
        prefix: stealthPrefix,
        scanPubkey,
        spendPubkey,
        encoded: encodeStealthAddress(stealthPrefix, scanPubkey, spendPubkey),
      },
      balance: miner.balance,
      totalPaid: miner.totalPaid,
      totalEarned: miner.totalEarned,
      firstSeenAt: miner.firstSeenAt,
      lastShareAt: miner.lastShareAt,
    }];
  });
}

/**
 * Update miner balance
 */
export async function updateMinerBalance(
  minerId: string,
  amountDelta: bigint,
  earnedDelta: bigint = 0n
): Promise<void> {
  await prisma.miner.update({
    where: { minerId },
    data: {
      balance: { increment: amountDelta },
      totalEarned: { increment: earnedDelta },
      lastShareAt: new Date(),
    },
  });
}

/**
 * Batch update miner balances (for share processing)
 */
export async function batchUpdateMinerBalances(
  updates: MinerBalanceUpdate[]
): Promise<void> {
  if (updates.length === 0) return;

  await prisma.$transaction(
    updates.map((update) =>
      prisma.miner.update({
        where: { minerId: update.minerId },
        data: {
          balance: { increment: update.amountDelta },
          totalEarned: { increment: update.earnedDelta ?? 0n },
          lastShareAt: new Date(),
        },
      })
    )
  );
}

// =============================================================================
// PAYOUT LOCKING (Double Payout Prevention)
// =============================================================================

/**
 * Claim eligible miners and return the balance and identity from the same update.
 */
export async function lockMinersForPayout(
  minBalance: bigint,
  claimToken: string
): Promise<StealthMiner[]> {
  const locked = await prisma.miner.updateManyAndReturn({
    where: {
      isStealth: true,
      balance: { gte: minBalance },
      stealthScanPubkey: { not: null },
      stealthSpendPubkey: { not: null },
      payoutLocked: false,
    },
    data: {
      payoutLocked: true,
      payoutLockedAt: new Date(),
      payoutClaimToken: claimToken,
    },
  });

  return mapStealthMiners(locked);
}

/**
 * Unlock miners after payout completion
 * Retries on failure to prevent miners being stuck locked
 */
export async function unlockMiners(claimToken: string): Promise<void> {
  const maxRetries = 3;
  let lastError: unknown;

  for (let attempt = 1; attempt <= maxRetries; attempt++) {
    try {
      const { count } = await prisma.miner.updateMany({
        where: { payoutLocked: true, payoutClaimToken: claimToken },
        data: {
          payoutLocked: false,
          payoutLockedAt: null,
          payoutClaimToken: null,
        },
      });

      logger.debug(`Unlocked ${String(count)} miners`);
      return;
    } catch (error) {
      lastError = error;
      if (attempt < maxRetries) {
        const delay = 100 * Math.pow(2, attempt - 1); // 100ms, 200ms, 400ms
        await new Promise((resolve) => setTimeout(resolve, delay));
        logger.warn(`Unlock miners retry ${attempt}/${maxRetries} after error`);
      }
    }
  }

  // Log but don't throw - cleanupStaleLocks will handle stuck miners
  logger.error(
    `Failed to unlock payout claims after ${maxRetries} retries: ${String(lastError)}. ` +
    `cleanupStaleLocks will recover them.`
  );
}

/**
 * Cleanup stale locks (for crash recovery)
 * Unlocks miners locked more than specified minutes ago
 */
export async function cleanupStaleLocks(maxAgeMinutes = 10): Promise<number> {
  const cutoff = new Date(Date.now() - maxAgeMinutes * 60 * 1000);

  const result = await prisma.miner.updateMany({
    where: {
      payoutLocked: true,
      payoutLockedAt: { lt: cutoff },
    },
    data: {
      payoutLocked: false,
      payoutLockedAt: null,
      payoutClaimToken: null,
    },
  });

  if (result.count > 0) {
    logger.warn(`Cleaned up ${String(result.count)} stale payout locks`);
  }

  return result.count;
}

/**
 * Get count of currently locked miners
 */
export async function getLockedMinersCount(): Promise<number> {
  return prisma.miner.count({
    where: { payoutLocked: true },
  });
}

// =============================================================================
// STEALTH PAYOUTS
// =============================================================================

/**
 * Create stealth payout record
 */
export async function createStealthPayout(
  minerId: string,
  workerName: string | null,
  amount: bigint,
  ephemeral: EphemeralOutput,
  claimToken: string
): Promise<number | null> {
  return prisma.$transaction(async (tx) => {
    // Lock the miner row until the reservation commits, and reject stale owners.
    const owner = await tx.miner.updateMany({
      where: { minerId, payoutLocked: true, payoutClaimToken: claimToken, balance: { gte: amount } },
      data: { payoutLocked: true },
    });
    if (owner.count === 0) return null;

    // A payout reserves the balance until confirmation debits it. A first-attempt
    // PENDING record may already have been sent if broadcast bookkeeping failed.
    const inFlight = await tx.stealthPayout.findFirst({
      where: { minerId, OR: [{ status: 'BROADCASTING' }, { status: 'PENDING', retryCount: 0 }] },
      select: { id: true },
    });
    if (inFlight) return null;

    const payout = await tx.stealthPayout.create({
      data: {
        minerId,
        workerName,
        amount,
        ephemeralPubkey: Buffer.from(ephemeral.ephemeralPubkey),
        viewTag: ephemeral.viewTag,
        destinationPubkey: Buffer.from(ephemeral.destinationPubkey),
      },
    });

    return payout.id;
  });
}

/**
 * Update payout status to broadcasting
 */
export async function markPayoutBroadcasting(
  payoutId: number,
  transactionId: string,
  outputIndex: number
): Promise<void> {
  await prisma.stealthPayout.update({
    where: { id: payoutId },
    data: {
      status: 'BROADCASTING',
      transactionId,
      outputIndex,
    },
  });
}

/**
 * Confirm stealth payout (transaction mined)
 */
export async function confirmStealthPayout(
  payoutId: number,
  transactionId: string,
  outputIndex: number,
  blockHash: string,
  blockDaaScore: bigint
): Promise<void> {
  const confirmed = await prisma.$transaction(async (tx) => {
    // Get payout details
    const payout = await tx.stealthPayout.findUnique({
      where: { id: payoutId },
      select: { minerId: true, amount: true },
    });

    if (!payout) {
      throw new Error(`Payout not found: ${String(payoutId)}`);
    }

    // Update payout status
    const updated = await tx.stealthPayout.updateMany({
      where: { id: payoutId, status: 'BROADCASTING' },
      data: {
        status: 'CONFIRMED',
        transactionId,
        outputIndex,
        blockHash,
        blockDaaScore,
        confirmedAt: new Date(),
      },
    });

    if (updated.count === 0) return false;

    // Update miner balance
    await tx.miner.update({
      where: { minerId: payout.minerId },
      data: {
        balance: { decrement: payout.amount },
        totalPaid: { increment: payout.amount },
      },
    });
    return true;
  });

  if (confirmed) logger.info(`Confirmed stealth payout (id: ${String(payoutId)}, tx: ${transactionId}, block: ${blockHash})`);
}

/**
 * Mark payout as failed
 */
export async function failStealthPayout(
  payoutId: number,
  errorMessage: string
): Promise<void> {
  const failed = await prisma.stealthPayout.updateMany({
    where: { id: payoutId, status: { in: ['PENDING', 'BROADCASTING'] } },
    data: {
      status: 'FAILED',
      errorMessage,
      retryCount: { increment: 1 },
    },
  });

  if (failed.count > 0) logger.warn(`Stealth payout failed (id: ${String(payoutId)}, error: ${errorMessage})`);
}

/**
 * Get pending stealth payouts
 */
export async function getPendingStealthPayouts(
  limit = 100
): Promise<StealthPayoutRecord[]> {
  const payouts = await prisma.stealthPayout.findMany({
    where: { status: 'PENDING' },
    orderBy: { createdAt: 'asc' },
    take: limit,
  });

  return payouts.map(mapPayoutRecord);
}

/**
 * Get broadcasting payouts (for confirmation checking)
 */
export async function getBroadcastingPayouts(
  limit = 100
): Promise<StealthPayoutRecord[]> {
  const payouts = await prisma.stealthPayout.findMany({
    where: { status: 'BROADCASTING' },
    orderBy: { createdAt: 'asc' },
    take: limit,
  });

  return payouts.map(mapPayoutRecord);
}

/**
 * Get payout by ID
 */
export async function getStealthPayout(payoutId: number): Promise<StealthPayoutRecord | null> {
  const payout = await prisma.stealthPayout.findUnique({
    where: { id: payoutId },
  });

  if (!payout) {
    return null;
  }

  return mapPayoutRecord(payout);
}

/**
 * Reset failed payouts for retry
 */
export async function resetFailedPayouts(maxRetries = 3): Promise<number> {
  const result = await prisma.stealthPayout.updateMany({
    where: {
      status: 'FAILED',
      retryCount: { lt: maxRetries },
    },
    data: {
      status: 'PENDING',
      errorMessage: null,
    },
  });

  return result.count;
}

// =============================================================================
// STATS
// =============================================================================

/**
 * Get payout statistics
 */
export async function getPayoutStats(): Promise<{
  pendingCount: number;
  pendingAmount: bigint;
  confirmedCount: number;
  confirmedAmount: bigint;
  failedCount: number;
}> {
  const [pending, broadcasting, confirmed, failed] = await Promise.all([
    prisma.stealthPayout.aggregate({
      where: { status: 'PENDING' },
      _count: true,
      _sum: { amount: true },
    }),
    prisma.stealthPayout.aggregate({
      where: { status: 'BROADCASTING' },
      _count: true,
      _sum: { amount: true },
    }),
    prisma.stealthPayout.aggregate({
      where: { status: 'CONFIRMED' },
      _count: true,
      _sum: { amount: true },
    }),
    prisma.stealthPayout.count({
      where: { status: 'FAILED' },
    }),
  ]);

  return {
    pendingCount: pending._count + broadcasting._count,
    pendingAmount: (pending._sum.amount ?? 0n) + (broadcasting._sum.amount ?? 0n),
    confirmedCount: confirmed._count,
    confirmedAmount: confirmed._sum.amount ?? 0n,
    failedCount: failed,
  };
}

// =============================================================================
// HELPERS
// =============================================================================

function mapPayoutRecord(payout: {
  id: number;
  minerId: string;
  workerName: string | null;
  amount: bigint;
  ephemeralPubkey: Uint8Array;
  viewTag: number;
  destinationPubkey: Uint8Array;
  transactionId: string | null;
  outputIndex: number | null;
  blockHash: string | null;
  blockDaaScore: bigint | null;
  status: string;
  errorMessage: string | null;
  retryCount: number;
  createdAt: Date;
  confirmedAt: Date | null;
}): StealthPayoutRecord {
  return {
    id: payout.id,
    minerId: payout.minerId,
    workerName: payout.workerName,
    amount: payout.amount,
    ephemeralPubkey: payout.ephemeralPubkey,
    viewTag: payout.viewTag,
    destinationPubkey: payout.destinationPubkey,
    transactionId: payout.transactionId,
    outputIndex: payout.outputIndex,
    blockHash: payout.blockHash,
    blockDaaScore: payout.blockDaaScore,
    status: payout.status as StealthPayoutStatus,
    errorMessage: payout.errorMessage,
    retryCount: payout.retryCount,
    createdAt: payout.createdAt,
    confirmedAt: payout.confirmedAt,
  };
}
