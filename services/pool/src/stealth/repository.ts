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
  // Existing unresolved payouts reserve the miner's balance, including records
  // from before the reservation check was introduced.
  const miners = await prisma.$queryRaw<Array<{
    minerId: string;
    workerName: string | null;
    stealthScanPubkey: Uint8Array;
    stealthSpendPubkey: Uint8Array;
    balance: bigint;
    totalPaid: bigint;
    totalEarned: bigint;
    firstSeenAt: Date;
    lastShareAt: Date | null;
  }>>`
    SELECT miner_id AS "minerId", worker_name AS "workerName",
           stealth_scan_pubkey AS "stealthScanPubkey", stealth_spend_pubkey AS "stealthSpendPubkey",
           balance, total_paid AS "totalPaid", total_earned AS "totalEarned",
           first_seen_at AS "firstSeenAt", last_share_at AS "lastShareAt"
      FROM miners_balance AS miner
     WHERE is_stealth AND balance >= ${minBalance}
       AND stealth_scan_pubkey IS NOT NULL AND stealth_spend_pubkey IS NOT NULL
       AND NOT EXISTS (
         SELECT 1 FROM stealth_payouts AS payout
          WHERE payout.miner_id = miner.miner_id AND payout.status IN ('PENDING', 'BROADCASTING')
       )
     ORDER BY balance DESC
  `;

  return miners.map((miner) => {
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
 * Reserve a batch before submitting its recipient transaction. A miner may
 * have only one unresolved payout; balance remains the unpaid ledger total.
 */
export async function reserveStealthPayouts(
  transactionId: string,
  payouts: Array<{ minerId: string; workerName: string; amount: bigint; ephemeral: EphemeralOutput }>
): Promise<void> {
  if (payouts.length === 0) return;

  const minerIds = payouts.map(payout => payout.minerId);
  await prisma.$transaction(async (tx) => {
    // Lock the ledger rows in a consistent order across payment workers.
    const miners = await tx.$queryRaw<Array<{ minerId: string; balance: bigint }>>`
      SELECT miner_id AS "minerId", balance FROM miners_balance
       WHERE is_stealth AND miner_id IN (${Prisma.join(minerIds)})
       ORDER BY miner_id FOR UPDATE
    `;
    const balances = new Map(miners.map(miner => [miner.minerId, miner.balance]));
    if (balances.size !== payouts.length || payouts.some(payout =>
      payout.amount <= 0n || (balances.get(payout.minerId) ?? 0n) < payout.amount
    )) {
      throw new Error('Payout balance changed before reservation');
    }

    // A separate statement sees reservations committed by a worker that held
    // the miner row locks before us.
    const outstanding = await tx.stealthPayout.findFirst({
      where: { minerId: { in: minerIds }, status: { in: ['PENDING', 'BROADCASTING'] } },
      select: { id: true },
    });
    if (outstanding) {
      throw new Error('Miner already has an unresolved stealth payout');
    }

    await tx.stealthPayout.createMany({
      data: payouts.map(({ minerId, workerName, amount, ephemeral }, outputIndex) => ({
        minerId,
        workerName,
        amount,
        ephemeralPubkey: Buffer.from(ephemeral.ephemeralPubkey),
        viewTag: ephemeral.viewTag,
        destinationPubkey: Buffer.from(ephemeral.destinationPubkey),
        status: 'BROADCASTING',
        transactionId,
        outputIndex,
      })),
    });
  }, { isolationLevel: Prisma.TransactionIsolationLevel.ReadCommitted });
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
    const { count } = await tx.stealthPayout.updateMany({
      where: { id: payoutId, transactionId, status: 'BROADCASTING' },
      data: {
        status: 'CONFIRMED',
        transactionId,
        outputIndex,
        blockHash,
        blockDaaScore,
        confirmedAt: new Date(),
      },
    });

    if (count === 0) return false;

    // Settle the reservation exactly once.
    await tx.miner.update({
      where: { minerId: payout.minerId },
      data: {
        balance: { decrement: payout.amount },
        totalPaid: { increment: payout.amount },
      },
    });
    return true;
  });

  if (confirmed) {
    logger.info(`Confirmed stealth payout (id: ${String(payoutId)}, tx: ${transactionId}, block: ${blockHash})`);
  }
}

/**
 * Mark payout as failed
 */
export async function failStealthPayout(
  payoutId: number,
  errorMessage: string
): Promise<void> {
  const { count } = await prisma.stealthPayout.updateMany({
    where: { id: payoutId, status: 'BROADCASTING' },
    data: {
      status: 'FAILED',
      errorMessage,
      retryCount: { increment: 1 },
    },
  });

  if (count > 0) {
    logger.warn(`Stealth payout failed (id: ${String(payoutId)}, error: ${errorMessage})`);
  }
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
  limit = 100,
  afterId = 0
): Promise<StealthPayoutRecord[]> {
  const payouts = await prisma.stealthPayout.findMany({
    where: { status: 'BROADCASTING', id: { gt: afterId } },
    orderBy: { id: 'asc' },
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
