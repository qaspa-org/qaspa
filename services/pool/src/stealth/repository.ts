/**
 * Stealth Repository
 *
 * CRUD operations for stealth miners and payouts using Prisma ORM.
 */

import { Prisma } from '@prisma/client';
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

export type StealthPayoutStatus = 'PENDING' | 'BROADCASTING' | 'CONFIRMED' | 'FAILED' | 'CANCELLED';

// Legacy PENDING/FAILED rows may have been submitted before their tx ID was saved.
const unresolvedStatuses = ['PENDING', 'BROADCASTING', 'FAILED'];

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

  const reserved = await prisma.stealthPayout.findMany({
    where: {
      minerId: { in: miners.map(m => m.minerId) },
      status: { in: unresolvedStatuses },
    },
    select: { minerId: true },
    distinct: ['minerId'],
  });
  const reservedIds = new Set(reserved.map(payout => payout.minerId));

  return miners
    .filter(m => !reservedIds.has(m.minerId))
    .filter((m): m is typeof m & { stealthScanPubkey: Buffer; stealthSpendPubkey: Buffer } =>
      m.stealthScanPubkey !== null && m.stealthSpendPubkey !== null
    )
    .map((miner) => {
      const scanPubkey = new Uint8Array(miner.stealthScanPubkey);
      const spendPubkey = new Uint8Array(miner.stealthSpendPubkey);
      return {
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
      };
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
 * Lock miners for payout (prevents double payouts)
 * Returns list of successfully locked miner IDs
 */
export async function lockMinersForPayout(
  minerIds: string[]
): Promise<string[]> {
  if (minerIds.length === 0) return [];

  // Atomically lock only unlocked miners
  await prisma.miner.updateMany({
    where: {
      minerId: { in: minerIds },
      payoutLocked: false,
    },
    data: {
      payoutLocked: true,
      payoutLockedAt: new Date(),
    },
  });

  // Return IDs of successfully locked miners
  const locked = await prisma.miner.findMany({
    where: {
      minerId: { in: minerIds },
      payoutLocked: true,
    },
    select: { minerId: true },
  });

  logger.info(`Locked ${String(locked.length)}/${String(minerIds.length)} miners for payout`);
  return locked.map(m => m.minerId);
}

/**
 * Unlock miners after payout completion
 * Retries on failure to prevent miners being stuck locked
 */
export async function unlockMiners(minerIds: string[]): Promise<void> {
  if (minerIds.length === 0) return;

  const maxRetries = 3;
  let lastError: unknown;

  for (let attempt = 1; attempt <= maxRetries; attempt++) {
    try {
      await prisma.miner.updateMany({
        where: { minerId: { in: minerIds } },
        data: {
          payoutLocked: false,
          payoutLockedAt: null,
        },
      });

      logger.debug(`Unlocked ${String(minerIds.length)} miners`);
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
    `Failed to unlock ${String(minerIds.length)} miners after ${maxRetries} retries: ${String(lastError)}. ` +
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
  ephemeral: EphemeralOutput
): Promise<number> {
  const payout = await prisma.stealthPayout.create({
    data: {
      minerId,
      workerName,
      amount,
      ephemeralPubkey: Buffer.from(ephemeral.ephemeralPubkey),
      viewTag: ephemeral.viewTag,
      destinationPubkey: Buffer.from(ephemeral.destinationPubkey),
    },
  });

  logger.info(`Created stealth payout (id: ${String(payout.id)}, miner: ${minerId}, amount: ${amount.toString()})`);

  return payout.id;
}

export interface PayoutReservation {
  minerId: string;
  workerName: string | null;
  amount: bigint;
  ephemeral: EphemeralOutput;
}

/** Save the entire batch before the wallet may submit the final transaction. */
export async function reservePayoutBatch(
  transactionId: string,
  confirmationAnchor: string,
  payouts: PayoutReservation[]
): Promise<void> {
  const minerIds = payouts.map(payout => payout.minerId);
  if (payouts.length === 0 || new Set(minerIds).size !== payouts.length) {
    throw new Error('Invalid payout batch');
  }
  await prisma.$transaction(async (tx) => {
    // Serialize competing reservations across payment processes. Re-read
    // outstanding payouts after acquiring the miner row locks.
    const miners = await tx.$queryRaw<Array<{ miner_id: string; balance: bigint }>>`
      SELECT miner_id, balance FROM miners_balance
      WHERE miner_id IN (${Prisma.join(minerIds)})
      ORDER BY miner_id FOR UPDATE
    `;
    const balances = new Map(miners.map(miner => [miner.miner_id, miner.balance]));
    if (payouts.some(payout => (balances.get(payout.minerId) ?? 0n) < payout.amount)) {
      throw new Error('Miner balance changed before payout reservation');
    }
    const unresolved = await tx.stealthPayout.findFirst({
      where: { minerId: { in: minerIds }, status: { in: unresolvedStatuses } },
      select: { id: true },
    });
    if (unresolved) throw new Error('Miner already has an unresolved payout');

    await tx.stealthPayout.createMany({
      data: payouts.map(({ minerId, workerName, amount, ephemeral }, outputIndex) => ({
        minerId,
        workerName,
        amount,
        ephemeralPubkey: Buffer.from(ephemeral.ephemeralPubkey),
        viewTag: ephemeral.viewTag,
        destinationPubkey: Buffer.from(ephemeral.destinationPubkey),
        transactionId,
        confirmationAnchor,
        outputIndex,
        status: 'BROADCASTING',
      })),
    });
  }, { isolationLevel: Prisma.TransactionIsolationLevel.ReadCommitted });
}

/** Settle all outputs together; only the worker that claims the rows can debit them. */
export async function settlePayoutBatch(
  transactionId: string,
  confirmationAnchor: string,
  blockHash: string,
  blockDaaScore: bigint
): Promise<number> {
  return prisma.$transaction(async (tx) => {
    const payouts = await tx.stealthPayout.updateManyAndReturn({
      where: { transactionId, confirmationAnchor, status: 'BROADCASTING' },
      data: { status: 'CONFIRMED', blockHash, blockDaaScore, confirmedAt: new Date() },
      select: { minerId: true, amount: true },
    });
    for (const payout of payouts) {
      await tx.miner.update({
        where: { minerId: payout.minerId },
        data: {
          balance: { decrement: payout.amount },
          totalPaid: { increment: payout.amount },
        },
      });
    }
    return payouts.length;
  }, { isolationLevel: Prisma.TransactionIsolationLevel.ReadCommitted });
}

export async function getTrackedPayoutBatches() {
  return prisma.stealthPayout.groupBy({
    by: ['transactionId', 'confirmationAnchor'],
    _min: { createdAt: true },
    where: {
      status: 'BROADCASTING',
      transactionId: { not: null },
      confirmationAnchor: { not: null },
    },
  });
}

/**
 * Mark payout as failed
 */
export async function failStealthPayout(
  payoutId: number,
  errorMessage: string
): Promise<void> {
  await prisma.stealthPayout.update({
    where: { id: payoutId },
    data: {
      status: 'FAILED',
      errorMessage,
      retryCount: { increment: 1 },
    },
  });

  logger.warn(`Stealth payout failed (id: ${String(payoutId)}, error: ${errorMessage})`);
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
      where: { status: { in: ['FAILED', 'CANCELLED'] } },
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
