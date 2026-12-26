/**
 * Stealth Repository
 *
 * CRUD operations for stealth miners and payouts using Prisma ORM.
 */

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
  const [miners, outstanding] = await Promise.all([
    prisma.miner.findMany({
      where: { isStealth: true, balance: { gte: minBalance } },
      orderBy: { balance: 'desc' },
    }),
    prisma.stealthPayout.findMany({
      where: outstandingPayout,
      select: { minerId: true },
      distinct: ['minerId'],
    }),
  ]);
  const reservedMiners = new Set(outstanding.map(({ minerId }) => minerId));

  return miners
    .filter((miner) => !reservedMiners.has(miner.minerId))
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

// Old FAILED rows can represent an accepted transfer with a lost response.
const outstandingPayout = { status: { not: 'CONFIRMED' }, reservationReleased: false };

export interface PayoutReservation {
  minerId: string;
  workerName: string | null;
  amount: bigint;
  ephemeral: EphemeralOutput;
}

/**
 * Reserve the full balance for each miner before the signed payout can be sent.
 * The miner row serializes reservations across processes; the ledger stays
 * unchanged until confirmation. New credits wait for the current payout.
 */
export async function reserveStealthPayouts(
  payouts: PayoutReservation[],
  transactionId: string,
  broadcastAnchor: string
): Promise<void> {
  await prisma.$transaction(async (tx) => {
    const minerIds = payouts.map(({ minerId }) => minerId).sort();
    for (const minerId of minerIds) {
      await tx.$queryRaw`SELECT miner_id FROM miners_balance WHERE miner_id = ${minerId} FOR UPDATE`;
    }

    for (const [outputIndex, payout] of payouts.entries()) {
      const miner = await tx.miner.findUnique({ where: { minerId: payout.minerId } });
      const outstanding = await tx.stealthPayout.findFirst({
        where: { minerId: payout.minerId, ...outstandingPayout },
        select: { id: true },
      });
      if (!miner?.isStealth || payout.amount <= 0n || miner.balance < payout.amount || outstanding) {
        throw new Error(`Payout balance is no longer available for ${payout.minerId}`);
      }

      await tx.stealthPayout.create({
        data: {
          minerId: payout.minerId,
          workerName: payout.workerName,
          amount: payout.amount,
          ephemeralPubkey: Buffer.from(payout.ephemeral.ephemeralPubkey),
          viewTag: payout.ephemeral.viewTag,
          destinationPubkey: Buffer.from(payout.ephemeral.destinationPubkey),
          transactionId,
          broadcastAnchor,
          outputIndex,
          status: 'BROADCASTING',
        },
      });
    }
  }, { isolationLevel: 'ReadCommitted' });
}

/** Settle all outputs of the accepted transaction in one database transaction. */
export async function confirmStealthPayouts(
  transactionId: string,
  broadcastAnchor: string,
  blockHash: string,
  blockDaaScore: bigint
): Promise<void> {
  await prisma.$transaction(async (tx) => {
    const where = { transactionId, broadcastAnchor, status: 'BROADCASTING', reservationReleased: false };
    const payouts = await tx.stealthPayout.findMany({ where, orderBy: { minerId: 'asc' } });
    for (const payout of payouts) {
      const updated = await tx.stealthPayout.updateMany({
        where: { ...where, id: payout.id },
        data: { status: 'CONFIRMED', blockHash, blockDaaScore, confirmedAt: new Date() },
      });

      if (updated.count === 1) {
        await tx.miner.update({
          where: { minerId: payout.minerId },
          data: {
            balance: { decrement: payout.amount },
            totalPaid: { increment: payout.amount },
          },
        });
      }
    }
  });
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
 * Only new reservations have a pre-submit chain anchor. Older unresolved
 * records remain reserved pending operator reconciliation.
 */
export async function getBroadcastingPayouts(): Promise<Array<{
  transactionId: string;
  broadcastAnchor: string;
  createdAt: Date;
}>> {
  const payouts = await prisma.stealthPayout.findMany({
    where: {
      status: 'BROADCASTING',
      reservationReleased: false,
      transactionId: { not: null },
      broadcastAnchor: { not: null },
    },
    orderBy: { createdAt: 'asc' },
    distinct: ['transactionId', 'broadcastAnchor'],
    select: { transactionId: true, broadcastAnchor: true, createdAt: true },
  });

  return payouts.flatMap((payout) => payout.transactionId && payout.broadcastAnchor ? [{
    transactionId: payout.transactionId,
    broadcastAnchor: payout.broadcastAnchor,
    createdAt: payout.createdAt,
  }] : []);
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
      reservationReleased: true,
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
