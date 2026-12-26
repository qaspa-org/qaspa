import { afterEach, describe, expect, it } from 'vitest';
import { randomUUID } from 'node:crypto';
import { PayoutsApiService } from '../../src/api/services/payouts-api.service';
import { prisma } from '../../src/core/infrastructure';
import {
  getStealthMinersWithBalance,
  getTrackedPayoutBatches,
  reservePayoutBatch,
  settlePayoutBatch,
} from '../../src/stealth/repository';

describe.runIf(process.env.RUN_PAYOUT_DATABASE_TESTS === '1')('payout settlement in PostgreSQL', () => {
  const minerIds = [randomUUID(), randomUUID()];
  const txId = 'a'.repeat(64);
  const anchor = 'b'.repeat(64);
  const blockHash = 'c'.repeat(64);

  afterEach(async () => {
    await prisma.stealthPayout.deleteMany({ where: { minerId: { in: minerIds } } });
    await prisma.miner.deleteMany({ where: { minerId: { in: minerIds } } });
  });

  const ephemeral = {
    ephemeralPubkey: Buffer.alloc(33),
    destinationPubkey: Buffer.alloc(32),
    viewTag: 0,
  };

  it('reserves a shared transaction, then debits every output exactly once', async () => {
    const balance = 1000n;
    await prisma.miner.createMany({
      data: minerIds.map(minerId => ({
        minerId, balance, isStealth: true,
        stealthScanPubkey: Buffer.alloc(32), stealthSpendPubkey: Buffer.alloc(32),
      })),
    });
    const payouts = minerIds.map(minerId => ({ minerId, workerName: null, amount: balance, ephemeral }));

    const reserved = await Promise.allSettled([
      reservePayoutBatch(txId, anchor, payouts),
      reservePayoutBatch('d'.repeat(64), anchor, payouts),
    ]);
    expect(reserved.filter(result => result.status === 'fulfilled')).toHaveLength(1);
    const winner = reserved[0]?.status === 'fulfilled' ? txId : 'd'.repeat(64);
    expect(await getTrackedPayoutBatches()).toContainEqual(expect.objectContaining({
      transactionId: winner, confirmationAnchor: anchor,
    }));
    await prisma.stealthPayout.updateMany({
      where: { transactionId: winner },
      data: { createdAt: new Date('2020-01-01T00:00:00Z') },
    });
    expect((await getStealthMinersWithBalance(balance)).filter(m => minerIds.includes(m.minerId))).toEqual([]);
    await expect(settlePayoutBatch(winner, 'e'.repeat(64), blockHash, 42n)).resolves.toBe(0);

    const counts = await Promise.all([
      settlePayoutBatch(winner, anchor, blockHash, 42n),
      settlePayoutBatch(winner, anchor, blockHash, 42n),
    ]);
    expect(counts.sort()).toEqual([0, 2]);

    const miners = await prisma.miner.findMany({ where: { minerId: { in: minerIds } } });
    expect(miners.map(miner => [miner.balance, miner.totalPaid])).toEqual([[0n, balance], [0n, balance]]);
    const records = await prisma.stealthPayout.findMany({
      where: { minerId: { in: minerIds } },
      orderBy: { outputIndex: 'asc' },
    });
    expect(records.map(p => [p.outputIndex, p.status, p.blockHash])).toEqual([
      [0, 'CONFIRMED', blockHash], [1, 'CONFIRMED', blockHash],
    ]);
  });

  it('holds legacy balances until their outcome is reconciled', async () => {
    await prisma.miner.createMany({
      data: minerIds.map(minerId => ({
        minerId, balance: 1000n, isStealth: true,
        stealthScanPubkey: Buffer.alloc(32), stealthSpendPubkey: Buffer.alloc(32),
      })),
    });
    await prisma.stealthPayout.createMany({
      data: minerIds.map((minerId, index) => ({
        minerId, amount: 1000n, ...ephemeral, status: index === 0 ? 'PENDING' : 'FAILED',
      })),
    });
    const eligible = async () =>
      (await getStealthMinersWithBalance(1000n)).filter(miner => minerIds.includes(miner.minerId));

    expect(await eligible()).toEqual([]);
    await prisma.stealthPayout.updateMany({
      where: { minerId: { in: minerIds }, status: { in: ['PENDING', 'FAILED'] } },
      data: { status: 'CANCELLED' },
    });
    expect(await eligible()).toHaveLength(2);
    const listed = await new PayoutsApiService(prisma).listPayouts({
      page: 1, limit: 10, type: 'stealth', status: 'FAILED', minerId: minerIds[0],
    });
    expect(listed.payouts).toEqual([]);
    expect(listed.total).toBe(0);
    expect(listed.stats.failed).toBeGreaterThanOrEqual(2);
  });
});
