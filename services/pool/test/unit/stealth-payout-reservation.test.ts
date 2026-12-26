import { randomUUID } from 'node:crypto';
import { afterAll, describe, expect, it, vi } from 'vitest';

// Use a real Prisma client on the disposable database even if another suite
// has already imported the application singleton with a different connection.
vi.mock('../../src/core/infrastructure', async () => {
  const { PrismaClient } = await import('@prisma/client');
  const { PrismaPg } = await import('@prisma/adapter-pg');
  return { prisma: new PrismaClient({
    adapter: new PrismaPg({ connectionString: process.env.PAYOUT_TEST_DATABASE_URL }),
  }) };
});

// Run against a disposable PostgreSQL database with Prisma migrations applied.
const databaseUrl = process.env.PAYOUT_TEST_DATABASE_URL;

describe.skipIf(!databaseUrl)('stealth payout reservations (PostgreSQL)', () => {
  const minerIds = [randomUUID(), randomUUID()];
  const anchor = 'a'.repeat(64);
  const transactionId = 'b'.repeat(64);
  const amount = 10_000n;
  const ephemeral = {
    ephemeralPubkey: new Uint8Array(33),
    destinationPubkey: new Uint8Array(32),
    viewTag: 0,
  };
  let prisma: typeof import('../../src/core/infrastructure').prisma | undefined;

  afterAll(async () => {
    if (prisma) {
      await prisma.stealthPayout.deleteMany({ where: { minerId: { in: minerIds } } });
      await prisma.miner.deleteMany({ where: { minerId: { in: minerIds } } });
      await prisma.$disconnect();
    }
  });

  it('reserves a batch once and settles all miners once, preserving later credits', async () => {
    ({ prisma } = await import('../../src/core/infrastructure'));
    const {
      reserveStealthPayouts,
      confirmStealthPayouts,
      getBroadcastingPayouts,
      getStealthMinersWithBalance,
    } = await import('../../src/stealth/repository');

    await prisma.miner.createMany({
      data: minerIds.map((minerId) => ({
        minerId, isStealth: true, balance: amount,
        stealthScanPubkey: new Uint8Array(32),
        stealthSpendPubkey: new Uint8Array(32),
      })),
    });
    const reservations = minerIds.map((minerId) => ({ minerId, amount, workerName: null, ephemeral }));

    await expect(reserveStealthPayouts([
      reservations[0],
      { ...reservations[1], amount: amount + 1n },
    ], 'c'.repeat(64), anchor)).rejects.toThrow('no longer available');

    // Concurrent payment processors cannot reserve the same balance.
    const results = await Promise.allSettled([
      reserveStealthPayouts(reservations, transactionId, anchor),
      reserveStealthPayouts(reservations, transactionId, anchor),
    ]);
    expect(results.map(({ status }) => status).sort()).toEqual(['fulfilled', 'rejected']);
    expect(await getBroadcastingPayouts()).toEqual([
      expect.objectContaining({ transactionId, broadcastAnchor: anchor }),
    ]);

    expect((await getStealthMinersWithBalance(amount)).filter(({ minerId }) =>
      minerIds.includes(minerId)
    )).toHaveLength(0);

    // A timeout or a lost submit response does not release the durable reservation.
    await prisma.stealthPayout.updateMany({ where: { transactionId }, data: { createdAt: new Date(0) } });
    await expect(reserveStealthPayouts(reservations, 'd'.repeat(64), anchor)).rejects.toThrow('no longer available');
    await prisma.miner.updateMany({ where: { minerId: { in: minerIds } }, data: { balance: { increment: 1_000n } } });

    await Promise.all([
      confirmStealthPayouts(transactionId, anchor, 'e'.repeat(64), 12n),
      confirmStealthPayouts(transactionId, anchor, 'e'.repeat(64), 12n),
    ]);
    expect(await prisma.stealthPayout.findMany({
      where: { minerId: { in: minerIds } },
      orderBy: { outputIndex: 'asc' },
      select: { status: true, outputIndex: true },
    })).toEqual([
      { status: 'CONFIRMED', outputIndex: 0 },
      { status: 'CONFIRMED', outputIndex: 1 },
    ]);
    expect((await getStealthMinersWithBalance(1_000n)).filter(({ minerId }) =>
      minerIds.includes(minerId)
    )).toHaveLength(2);
    expect(await prisma.miner.findMany({
      where: { minerId: { in: minerIds } },
      select: { balance: true, totalPaid: true },
    })).toEqual([
      { balance: 1_000n, totalPaid: amount },
      { balance: 1_000n, totalPaid: amount },
    ]);
  });
});
