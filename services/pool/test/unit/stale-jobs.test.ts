import { afterEach, describe, expect, it, vi } from 'vitest';
import { JobManager } from '../../src/stratum/jobs';
import { redisJobCache } from '../../src/stratum/redis-job-cache';

// Local invalidation does not perform proof-of-work validation.
vi.mock('../../src/stratum/pow', () => ({ PowValidator: class {} }));
vi.mock('../../src/instance-identity', () => ({
  getInstanceId: () => 'issuer',
  isInstanceIdInitialized: () => true,
}));

describe('stale job notifications', () => {
  afterEach(() => vi.restoreAllMocks());

  function createManager() {
    const manager = new JobManager();
    manager.enableMultiInstance();
    const validator = manager.getShareValidator();
    for (const jobId of ['first', 'second']) {
      validator.registerJob(jobId, {
        prePoWHash: '00',
        bits: 0,
        timestamp: 0n,
        isStale: false,
      });
    }
    return { manager, validator };
  }

  it.each([
    { jobId: 'first', secondStale: false },
    { jobId: null, secondStale: true },
  ])('applies a received invalidation locally (jobId: $jobId)', ({ jobId, secondStale }) => {
    const { manager, validator } = createManager();
    const markStale = vi.spyOn(redisJobCache, 'markStale').mockResolvedValue(undefined);
    const markAllStale = vi.spyOn(redisJobCache, 'markAllStale').mockResolvedValue(undefined);

    manager.markJobsStaleLocally(jobId);

    expect(validator.getJob('first')?.isStale).toBe(true);
    expect(validator.getJob('second')?.isStale).toBe(secondStale);
    expect(markStale).not.toHaveBeenCalled();
    expect(markAllStale).not.toHaveBeenCalled();
  });

  it('still forwards originating invalidations to the Redis cache', () => {
    const { manager, validator } = createManager();
    const markStale = vi.spyOn(redisJobCache, 'markStale').mockResolvedValue(undefined);
    const markAllStale = vi.spyOn(redisJobCache, 'markAllStale').mockResolvedValue(undefined);

    manager.markJobStale('first');
    expect(validator.getJob('first')?.isStale).toBe(true);
    expect(markStale).toHaveBeenCalledTimes(1);
    expect(markStale).toHaveBeenCalledWith('first', 'issuer');

    manager.markAllJobsStale();
    expect(validator.getJob('second')?.isStale).toBe(true);
    expect(markAllStale).toHaveBeenCalledTimes(1);
  });
  it('keeps local invalidation after a failed Redis write and an old successful read', async () => {
    const { manager, validator } = createManager();
    const old = { ...validator.getJob('first')!, instanceId: 'issuer' };
    vi.spyOn(redisJobCache, 'markAllStale').mockRejectedValue(new Error('write failed'));
    const read = vi.spyOn(redisJobCache, 'getJob').mockResolvedValue(old);
    manager.markAllJobsStale();
    await Promise.resolve();
    expect(await validator.getJobAsync('first')).toMatchObject({ isStale: true });
    expect(read).not.toHaveBeenCalled();
    await expect(validator.validateShareAsync({ jobId: 'first', nonce: '', extranonce2: '', timestamp: '' }, 1))
      .resolves.toMatchObject({ valid: false, error: 'Stale share' });
  });

  it('keeps local invalidation when it happens during a shared read', async () => {
    const { manager, validator } = createManager();
    const old = { ...validator.getJob('first')!, instanceId: 'issuer' };
    vi.spyOn(redisJobCache, 'getJob').mockImplementation(async () => {
      manager.markJobsStaleLocally('first');
      return old;
    });
    expect(await validator.getJobAsync('first')).toMatchObject({ isStale: true });
  });

  it('still requires a shared freshness result for locally fresh jobs', async () => {
    const { validator } = createManager();
    vi.spyOn(redisJobCache, 'getJob').mockRejectedValue(new Error('read failed'));
    expect(await validator.getJobAsync('first')).toBeUndefined();
  });

});
