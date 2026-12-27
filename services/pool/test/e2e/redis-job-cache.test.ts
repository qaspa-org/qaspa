import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { createClient } from 'redis';
import { RedisJobCache } from '../../src/stratum/redis-job-cache';
import { ShareValidator } from '../../src/stratum/shares';
import { initInstanceId, resetInstanceId } from '../../src/instance-identity';

const socket = process.env.POOL_TEST_REDIS_SOCKET;
const url = process.env.POOL_TEST_REDIS_URL;
const redis = socket
  ? createClient({ socket: { path: socket } })
  : url ? createClient({ url }) : undefined;

vi.mock('../../src/redis', () => ({
  getRedis: () => redis,
  isRedisInitialized: () => redis?.isReady ?? false,
}));

// Exercise the stale-job decision independently of PoW.
vi.mock('../../src/stratum/pow', () => ({
  PowValidator: class {},
}));

const job = {
  prePoWHash: 'fixture-hash',
  bits: 1,
  timestamp: 100n,
  isStale: false,
  instanceId: 'issuer',
};

describe.skipIf(!redis)('Redis job freshness (requires an isolated Redis)', () => {
  const writer = new RedisJobCache();
  const reader = new RedisJobCache();

  beforeAll(async () => {
    await redis!.connect();
    initInstanceId('issuer');
  });
  afterAll(async () => {
    resetInstanceId();
    await redis!.quit();
  });

  it('rejects pre-invalidation jobs without Pub/Sub and keeps concurrently registered replacements fresh', async () => {
    const validator = new ShareValidator();
    validator.enableMultiInstance();
    validator.registerJob('owned', job);
    await writer.setJob('shared', job);
    expect(await reader.getJob('shared')).toMatchObject({ isStale: false });

    await Promise.all([writer.markAllStale(), writer.setJob('replacement', job)]);

    expect(await reader.getJob('shared')).toMatchObject({ isStale: true });
    for (const jobId of ['owned', 'shared']) {
      await expect(
        validator.validateShareAsync(
          {
            jobId,
            nonce: '',
            extranonce2: '',
            timestamp: '',
          },
          1
        )
      ).resolves.toMatchObject({ valid: false, error: 'Stale share' });
    }
    expect(await reader.getJob('replacement')).toMatchObject({ isStale: false });
    expect(await redis!.ttl('job:replacement')).toBeGreaterThan(0);
  });

  it('keeps old jobs stale when the generation key is lost and recreated', async () => {
    await writer.setJob('old', job);
    await redis!.del('pool:jobs:generation:issuer');
    expect(await reader.getJob('old')).toMatchObject({ isStale: true });
    await writer.setJob('new', job);
    expect(await reader.getJob('old')).toMatchObject({ isStale: true });
    expect(await reader.getJob('new')).toMatchObject({ isStale: false });
  });

  it('does not trust pre-upgrade hashes or resurrect deleted jobs from memory', async () => {
    await redis!.hSet('job:legacy', {
      ...job,
      timestamp: '100',
      isStale: '0',
    });
    expect(await reader.getJob('legacy')).toMatchObject({ isStale: true });
    await writer.setJob('deleted', job);
    expect(await reader.getJob('deleted')).toMatchObject({ isStale: false });
    await redis!.del('job:deleted');
    expect(await reader.getJob('deleted')).toBeNull();
  });

  it('marks the shared and issuing copies stale for a single job', async () => {
    await writer.setJob('single', job);
    await writer.markStale('single', 'issuer');
    expect(await reader.getJob('single')).toMatchObject({ isStale: true });
    expect(await reader.getJob('single', 'issuer')).toMatchObject({ isStale: true });
  });

  it('keeps an issuing instance’s job when another instance registers the same ID', async () => {
    const validator = new ShareValidator();
    validator.enableMultiInstance();
    validator.registerJob('same-id', job);
    await writer.setJob('same-id', { ...job, instanceId: 'other', prePoWHash: 'other-hash' });
    expect(await validator.getJobAsync('same-id')).toMatchObject(job);
    expect(await reader.getJob('same-id')).toMatchObject({ prePoWHash: 'other-hash' });
  });
});
