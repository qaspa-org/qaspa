import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { createClient } from 'redis';
import { initInstanceId, resetInstanceId } from '../../src/instance-identity';
import type { Block } from '../../src/network/types';
import { JobManager } from '../../src/stratum/jobs';
import { redisJobCache } from '../../src/stratum/redis-job-cache';

const url = process.env.POOL_TEST_REDIS_URL;
const redis = url ? createClient({ url }) : undefined;

vi.mock('../../src/redis', () => ({
  getRedis: () => redis,
  isRedisInitialized: () => redis?.isReady ?? false,
}));
vi.mock('../../src/stratum/pow', () => ({
  PowValidator: class {
    validateShare() { return { valid: true, isBlock: false, hash: 'ab'.repeat(32) }; }
    computePrePoWHash(header: { hashMerkleRoot: string }) { return header.hashMerkleRoot; }
  },
  bitsToTarget: () => 1n,
}));

const template = (root: string) => ({
  block: {
    header: {
      version: 1, parentsByLevel: [], hashMerkleRoot: root, acceptedIdMerkleRoot: '', utxoCommitment: '',
      timestamp: 10n, bits: 1, nonce: 0n, daaScore: 0n, blueWork: '', blueScore: 0n, pruningPoint: '',
    },
    transactions: [],
  } as Block,
  isSynced: true,
  timestamp: 0,
});
const settle = () => new Promise((resolve) => setTimeout(resolve, 200));

describe.skipIf(!redis)('stale notices between pool instances (requires an isolated Redis)', () => {
  const manager = new JobManager();
  const submit = (jobId: string) => manager.getShareValidator().validateShareAsync(
    { jobId, nonce: '000000000000002a', extranonce2: '', timestamp: '100' }, 512
  );

  beforeAll(async () => {
    initInstanceId('aa');
    await redis!.connect();
    manager.enableMultiInstance();
    // Same wiring as in index.ts.
    await redisJobCache.initSubscriber();
  });
  afterAll(async () => {
    await redisJobCache.shutdown();
    await redis!.quit();
    resetInstanceId();
  });

  it('keeps the new job fresh after the notice about the previous one comes back', async () => {
    const first = manager.createJob(template('first'));
    await settle();
    const second = manager.createJob(template('second'));
    await settle();

    await expect(submit(first.jobId)).resolves.toMatchObject({ valid: false, error: 'Stale share' });
    await expect(submit(second.jobId)).resolves.toMatchObject({ valid: true });
  });

  it('keeps own jobs fresh when another instance gets a new template', async () => {
    const own = manager.createJob(template('own'));
    await settle();
    // What the other instance does in markAllStale().
    await redis!.set('pool:jobs:generation:bb', 'next');
    await redis!.publish('pool:jobs:stale', JSON.stringify({ instanceId: 'bb', jobId: null }));
    await settle();

    await expect(submit(own.jobId)).resolves.toMatchObject({ valid: true });
  });

  it('rejects a job of another instance once that instance invalidates it', async () => {
    await redisJobCache.setJob('remote', {
      prePoWHash: 'remote', bits: 1, timestamp: 10n, isStale: false, instanceId: 'bb',
    });
    await expect(submit('remote')).resolves.toMatchObject({ valid: true });
    await redis!.set('pool:jobs:generation:bb', 'after-remote');
    await expect(submit('remote')).resolves.toMatchObject({ valid: false, error: 'Stale share' });
  });

  it('does not mark a job of another instance stale for its own reused ID', async () => {
    const own = manager.createJob(template('reused'));
    await settle();
    await redisJobCache.setJob(own.jobId, {
      prePoWHash: 'theirs', bits: 1, timestamp: 10n, isStale: false, instanceId: 'bb',
    });
    manager.markJobStale(own.jobId);
    await settle();
    expect(await redisJobCache.getJob(own.jobId)).toMatchObject({ prePoWHash: 'theirs', isStale: false });
    expect(await redisJobCache.getJob(own.jobId, 'aa')).toMatchObject({ isStale: true });
  });
});
