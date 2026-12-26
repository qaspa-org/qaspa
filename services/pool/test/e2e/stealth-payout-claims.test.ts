// Run against a disposable database initialized with the pool's Prisma migrations.
import { randomUUID } from 'node:crypto';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import type { PrismaClient } from '@prisma/client';

const databaseUrl = process.env.PAYOUT_CLAIMS_TEST_DATABASE_URL;

// Inject only the database connection; repository operations use real PostgreSQL.
vi.mock('../../src/core/infrastructure', async () => {
  const { PrismaClient } = await import('@prisma/client');
  const { PrismaPg } = await import('@prisma/adapter-pg');
  const adapter = new PrismaPg({ connectionString: process.env.PAYOUT_CLAIMS_TEST_DATABASE_URL });
  return { prisma: new PrismaClient({ adapter }) };
});

describe.skipIf(!databaseUrl)('Stealth payout claims (PostgreSQL)', () => {
  let prisma: PrismaClient;
  let repository: typeof import('../../src/stealth/repository');
  const minerId = randomUUID();
  const key = new Uint8Array(32).fill(1);

  beforeAll(async () => {
    ({ prisma } = await import('../../src/core/infrastructure'));
    repository = await import('../../src/stealth/repository');
    await prisma.miner.create({
      data: {
        minerId, balance: 100n, isStealth: true, stealthScanPubkey: key, stealthSpendPubkey: key,
      },
    });
  });

  afterAll(async () => {
    if (!prisma) return;
    await prisma.stealthPayout.deleteMany({ where: { minerId } });
    await prisma.miner.deleteMany({ where: { minerId } });
    await prisma.$disconnect();
  });

  it('serializes claims, fences expired owners, and reserves the balance through confirmation', async () => {
    const tokens = [randomUUID(), randomUUID()];
    const claims = await Promise.all(tokens.map(token => repository.lockMinersForPayout(100n, token)));
    expect(claims.map(rows => rows.length).sort()).toEqual([0, 1]);
    const winnerIndex = claims.findIndex(rows => rows.length === 1);
    const winner = tokens[winnerIndex];
    expect(claims[winnerIndex][0]).toMatchObject({ minerId, balance: 100n });
    await repository.unlockMiners(tokens[1 - winnerIndex]);
    expect(await prisma.miner.findUnique({ where: { minerId } })).toMatchObject({
      payoutLocked: true, payoutClaimToken: winner,
    });

    await prisma.miner.update({ where: { minerId }, data: { payoutLockedAt: new Date(0) } });
    expect(await repository.cleanupStaleLocks()).toBe(1);
    const replacement = randomUUID();
    expect(await repository.lockMinersForPayout(100n, replacement)).toHaveLength(1);
    await repository.unlockMiners(winner);

    const reserve = (token: string) => repository.createStealthPayout(
      minerId, null, 100n, { ephemeralPubkey: new Uint8Array(33).fill(2), destinationPubkey: key, viewTag: 1 }, token
    );
    expect(await reserve(winner)).toBeNull();
    const payoutId = await reserve(replacement);
    expect(payoutId).not.toBeNull();

    await repository.unlockMiners(replacement);
    const next = randomUUID();
    expect(await repository.lockMinersForPayout(100n, next)).toHaveLength(1);
    expect(await reserve(next)).toBeNull(); // PENDING can represent an ambiguous broadcast.

    const txId = randomUUID();
    await repository.markPayoutBroadcasting(payoutId!, txId, 0);
    expect(await reserve(next)).toBeNull();
    const confirm = () => repository.confirmStealthPayout(payoutId!, txId, 0, 'block', 1n);
    await Promise.all([confirm(), confirm()]);
    await repository.unlockMiners(next);

    expect(await repository.lockMinersForPayout(100n, randomUUID())).toEqual([]);
    expect(await prisma.miner.findUnique({ where: { minerId } })).toMatchObject({
      balance: 0n, totalPaid: 100n, payoutLocked: false, payoutClaimToken: null,
    });
  });
});
