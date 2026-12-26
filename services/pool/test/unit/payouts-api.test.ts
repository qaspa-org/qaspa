import { once } from 'node:events';
import type { Server } from 'node:http';
import type { PrismaClient } from '@prisma/client';
import express from 'express';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { createPayoutsRouteV2 } from '../../src/api/routes/v2/payouts.route';
import { PayoutsApiService } from '../../src/api/services/payouts-api.service';

vi.mock('../../src/utils/logger', () => ({ default: { error: vi.fn() } }));

describe('public payout history', () => {
  const regularPayout = {
    id: 1,
    minerId: 'regular-recipient',
    workerName: 'regular-worker',
    amount: 10n,
    address: 'regular-recipient',
    transactionId: 'regular-transaction',
    blockHash: null,
    status: 'CONFIRMED',
    createdAt: new Date('2026-01-01T00:00:00Z'),
    confirmedAt: null,
  };
  const stealthPayout = {
    ...regularPayout,
    id: 2,
    minerId: 'stealth-recipient',
    workerName: 'stealth-worker',
    amount: 20n,
    transactionId: 'stealth-transaction',
  };
  const stats = {
    pending: 0,
    pendingAmount: '0',
    confirmed: 2,
    confirmedAmount: '30',
    failed: 0,
  };
  const prisma = {
    $queryRaw: vi.fn(async (_strings: TemplateStringsArray, ...values: unknown[]) => {
      const filter = values.find((value): value is { values: unknown[] } =>
        typeof value === 'object' && value !== null && 'values' in value
      );
      if (values.includes(false) || filter?.values.includes(stealthPayout.minerId)) {
        return [{ id: null, total: 0n }];
      }
      return [{ ...regularPayout, type: 'regular', total: 1n }];
    }),
    regularPayout: {
      findMany: vi.fn(async ({ where }: { where: { minerId?: string } }) =>
        !where.minerId || where.minerId === regularPayout.minerId ? [regularPayout] : []
      ),
      groupBy: vi
        .fn()
        .mockResolvedValue([
          {
            status: regularPayout.status,
            _count: { id: 1 },
            _sum: { amount: regularPayout.amount },
          },
        ]),
    },
    stealthPayout: {
      findMany: vi.fn().mockResolvedValue([stealthPayout]),
      groupBy: vi
        .fn()
        .mockResolvedValue([
          {
            status: stealthPayout.status,
            _count: { id: 1 },
            _sum: { amount: stealthPayout.amount },
          },
        ]),
    },
  };

  let server: Server;
  let baseUrl: string;

  beforeAll(async () => {
    const app = express();
    app.use(
      '/api/v1',
      createPayoutsRouteV2(new PayoutsApiService(prisma as unknown as PrismaClient))
    );
    server = app.listen(0, '127.0.0.1');
    await once(server, 'listening');
    const address = server.address();
    if (!address || typeof address === 'string') throw new Error('Missing listening port');
    baseUrl = `http://127.0.0.1:${address.port}/api/v1/payouts`;
  });

  afterAll(async () => {
    await new Promise<void>((resolve, reject) =>
      server.close((error) => (error ? reject(error) : resolve()))
    );
  });

  async function get(suffix = ''): Promise<unknown> {
    const response = await fetch(baseUrl + suffix);
    expect(response.status).toBe(200);
    return response.json();
  }

  it.each(['', '?type=regular&minerId=regular-recipient&status=CONFIRMED'])(
    'returns regular transaction details and global totals (%s)',
    async (query) => {
      expect(await get(query)).toMatchObject({
        payouts: [
          {
            type: 'regular',
            minerId: regularPayout.minerId,
            workerName: regularPayout.workerName,
            transactionId: regularPayout.transactionId,
            amount: '10',
          },
        ],
        total: 1,
        stats,
      });
      expect(prisma.stealthPayout.findMany).not.toHaveBeenCalled();
    }
  );

  it.each([
    '?type=stealth',
    '?minerId=stealth-recipient',
    '?type=stealth&minerId=stealth-recipient&status=CONFIRMED',
  ])('does not expose stealth history or filtered counts (%s)', async (query) => {
    expect(await get(query)).toEqual({ payouts: [], total: 0, page: 1, limit: 50, stats });
    expect(prisma.stealthPayout.findMany).not.toHaveBeenCalled();
  });

  it('keeps pool-wide stats independent of recipient and status filters', async () => {
    expect(await get('/stats?minerId=stealth-recipient&status=FAILED')).toEqual(stats);
    expect(prisma.stealthPayout.groupBy).toHaveBeenLastCalledWith({
      by: ['status'],
      _count: { id: true },
      _sum: { amount: true },
    });
  });
});
