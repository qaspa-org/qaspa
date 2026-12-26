/**
 * Payouts API Service
 *
 * Application service for payouts API endpoints.
 */

import type { PrismaClient, RegularPayout } from '@prisma/client';

export type PayoutStatus = 'PENDING' | 'BROADCASTING' | 'CONFIRMED' | 'FAILED';
export type PayoutType = 'stealth' | 'regular';

export interface PayoutApiResponse {
  id: number;
  type: 'regular';
  minerId: string;
  workerName: string | null;
  amount: string;
  address: string | null;
  transactionId: string | null;
  blockHash: string | null;
  status: PayoutStatus;
  createdAt: string;
  confirmedAt: string | null;
}

export interface PayoutsListOptions {
  page: number;
  limit: number;
  status?: PayoutStatus;
  minerId?: string;
  type?: PayoutType;
}

export interface PayoutsStats {
  pending: number;
  pendingAmount: string;
  confirmed: number;
  confirmedAmount: string;
  failed: number;
}

export interface PayoutsListResult {
  payouts: PayoutApiResponse[];
  total: number;
  page: number;
  limit: number;
  stats: PayoutsStats;
}

export class PayoutsApiService {
  constructor(private readonly prisma: PrismaClient) {}

  async listPayouts(options: PayoutsListOptions): Promise<PayoutsListResult> {
    const { page, limit, status, minerId, type } = options;
    const offset = (page - 1) * limit;

    // Build where clause
    const where: { status?: string; minerId?: string } = {};
    if (status) where.status = status;
    if (minerId) where.minerId = minerId;

    // Public history contains regular payouts only. Stealth payouts contribute
    // to global stats, which are independent of the caller's filters.
    const [regularPayouts, stats] = await Promise.all([
      type === 'stealth'
        ? Promise.resolve([])
        : this.prisma.regularPayout.findMany({
            where,
            orderBy: { createdAt: 'desc' },
          }),
      this.getStats(),
    ]);

    return {
      payouts: regularPayouts
        .slice(offset, offset + limit)
        .map((p) => this.mapRegularPayout(p)),
      total: regularPayouts.length,
      page,
      limit,
      stats,
    };
  }

  async getStats(): Promise<PayoutsStats> {
    const [stealthStats, regularStats] = await Promise.all([
      this.prisma.stealthPayout.groupBy({
        by: ['status'],
        _count: { id: true },
        _sum: { amount: true },
      }),
      this.prisma.regularPayout.groupBy({
        by: ['status'],
        _count: { id: true },
        _sum: { amount: true },
      }),
    ]);

    let pending = 0;
    let pendingAmount = BigInt(0);
    let confirmed = 0;
    let confirmedAmount = BigInt(0);
    let failed = 0;

    const processStats = (
      stats: Array<{ status: string; _count: { id: number }; _sum: { amount: bigint | null } }>
    ): void => {
      for (const row of stats) {
        const count = row._count.id;
        const amount = row._sum.amount ?? BigInt(0);

        switch (row.status) {
          case 'PENDING':
          case 'BROADCASTING':
            pending += count;
            pendingAmount += amount;
            break;
          case 'CONFIRMED':
            confirmed += count;
            confirmedAmount += amount;
            break;
          case 'FAILED':
            failed += count;
            break;
        }
      }
    };

    processStats(stealthStats);
    processStats(regularStats);

    return {
      pending,
      pendingAmount: pendingAmount.toString(),
      confirmed,
      confirmedAmount: confirmedAmount.toString(),
      failed,
    };
  }

  private mapRegularPayout(payout: RegularPayout): PayoutApiResponse {
    return {
      id: payout.id,
      type: 'regular',
      minerId: payout.minerId,
      workerName: payout.workerName,
      amount: payout.amount.toString(),
      address: payout.address,
      transactionId: payout.transactionId,
      blockHash: payout.blockHash,
      status: payout.status as PayoutStatus,
      createdAt: payout.createdAt.toISOString(),
      confirmedAt: payout.confirmedAt?.toISOString() ?? null,
    };
  }
}
