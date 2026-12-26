import { randomBytes } from 'node:crypto';
import { afterAll, describe, expect, it } from 'vitest';
import { disconnectPrisma, prisma } from '../../src/core/infrastructure';
import { claimAcceptedShare } from '../../src/stratum/accepted-shares';

describe('accepted share claims (PostgreSQL)', () => {
  const hashes = [randomBytes(32), randomBytes(32)];

  afterAll(async () => {
    try {
      await prisma.acceptedShareClaim.deleteMany({ where: { powHash: { in: hashes } } });
    } finally {
      await disconnectPrisma();
    }
  });

  it('credits a work identity only once across concurrent claims', async () => {
    const hash = hashes[0].toString('hex');
    const results = await Promise.all([
      claimAcceptedShare(hash),
      claimAcceptedShare(hash),
      claimAcceptedShare(hash),
    ]);

    expect(results.filter(Boolean)).toHaveLength(1);
    await expect(claimAcceptedShare(hashes[1].toString('hex'))).resolves.toBe(true);
  });
});
