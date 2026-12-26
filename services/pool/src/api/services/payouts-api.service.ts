/**
 * Payouts API Service
 *
 * Application service for payouts API endpoints.
 */

import { Prisma, type PrismaClient } from '@prisma/client';

export type PayoutStatus = 'PENDING' | 'BROADCASTING' | 'CONFIRMED' | 'FAILED';
export type PayoutType = 'stealth' | 'regular';

export interface PayoutApiResponse {
  id: number;
  type: PayoutType;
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

type PayoutPageRow =
  | (Omit<PayoutApiResponse, 'amount' | 'createdAt' | 'confirmedAt'> & {
      amount: bigint;
      createdAt: Date;
      confirmedAt: Date | null;
      total: bigint;
    })
  | { id: null; total: bigint };

export class PayoutsApiService {
  constructor(private readonly prisma: PrismaClient) {}

  async listPayouts(options: PayoutsListOptions): Promise<PayoutsListResult> {
    const { page, limit, status, minerId, type } = options;
    // Offsets beyond the safe integer range cannot match rows with these Int IDs.
    const offset = BigInt(Math.min((page - 1) * limit, Number.MAX_SAFE_INTEGER));
    const filters = [Prisma.sql`TRUE`];
    if (status) filters.push(Prisma.sql`status = ${status}`);
    if (minerId) filters.push(Prisma.sql`miner_id = ${minerId}`);
    const where = Prisma.join(filters, ' AND ');

    // Count and page the same snapshot. Let PostgreSQL plan the scans separately
    // instead of materializing the full combined history for both consumers.
    const [rows, stats] = await Promise.all([
      this.prisma.$queryRaw<PayoutPageRow[]>`
        WITH matching AS NOT MATERIALIZED (
          SELECT id, 'stealth' AS type, miner_id, worker_name, amount,
                 NULL::varchar AS address, transaction_id, block_hash, status,
                 created_at, confirmed_at
          FROM stealth_payouts
          WHERE ${type !== 'regular'} AND ${where}
          UNION ALL
          SELECT id, 'regular' AS type, miner_id, worker_name, amount,
                 address, transaction_id, block_hash, status, created_at, confirmed_at
          FROM regular_payouts
          WHERE ${type !== 'stealth'} AND ${where}
        ),
        page_rows AS (
          SELECT *
          FROM matching
          ORDER BY created_at DESC, type DESC, id DESC
          LIMIT ${limit} OFFSET ${offset}
        )
        SELECT p.id, p.type, p.miner_id AS "minerId", p.worker_name AS "workerName",
               p.amount, p.address, p.transaction_id AS "transactionId",
               p.block_hash AS "blockHash", p.status, p.created_at AS "createdAt",
               p.confirmed_at AS "confirmedAt", totals.total
        FROM (SELECT count(*) AS total FROM matching) totals
        LEFT JOIN page_rows p ON TRUE
        ORDER BY p.created_at DESC, p.type DESC, p.id DESC
      `,
      this.getStats(),
    ]);

    const payouts = rows.flatMap((row): PayoutApiResponse[] => {
      if (row.id === null) return [];
      return [
        {
          id: row.id,
          type: row.type,
          minerId: row.minerId,
          workerName: row.workerName,
          amount: row.amount.toString(),
          address: row.address,
          transactionId: row.transactionId,
          blockHash: row.blockHash,
          status: row.status,
          createdAt: row.createdAt.toISOString(),
          confirmedAt: row.confirmedAt?.toISOString() ?? null,
        },
      ];
    });

    return {
      payouts,
      total: Number(rows[0]?.total ?? 0n),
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
}
