import { afterEach, describe, expect, it, vi } from 'vitest';
import { handleValidatedShare } from '../../src/stratum/share-handler';
import { ConnectionProtection } from '../../src/stratum/protection';
import { RedisRateLimiter } from '../../src/stratum/redis-rate-limiter';
import type { ShareResult } from '../../src/stratum/shares';

vi.mock('../../src/redis', () => ({ isRedisInitialized: () => false, getRedis: vi.fn() }));

const result: ShareResult = { valid: true, isBlock: false, hash: 'ab'.repeat(32) };
const defaults = () => ({
  claim: vi.fn().mockResolvedValue(true),
  record: vi.fn().mockReturnValue(null),
  submitBlock: vi.fn().mockResolvedValue(undefined),
  blockError: vi.fn(),
});

describe('share result handling', () => {
  afterEach(() => vi.restoreAllMocks());

  it('submits a network solution without credit when assigned share difficulty is missed', async () => {
    const handling = defaults();
    const networkOnly: ShareResult = {
      valid: false, isBlock: true, hash: 'ab'.repeat(32), error: 'Hash above target',
      solution: { prePoWHash: 'cd'.repeat(32), nonce: 42n, timestamp: 100n },
    };
    const outcome = await handleValidatedShare(networkOnly, handling);
    expect(handling.submitBlock).toHaveBeenCalledTimes(1);
    expect(handling.claim).toHaveBeenCalledTimes(1);
    expect(outcome).toEqual({ error: 'Hash above target', disconnect: false });
    expect(handling.record.mock.calls).toEqual([[true, 'rate'], [true, 'verdict']]);
  });

  it('does not ban a miner for finding blocks below the share difficulty, but counts replays', async () => {
    const protection = new ConnectionProtection({ maxSharesPerSecond: 1000, maxInvalidSharesPercent: 50 });
    const submit = (claimed: boolean) => handleValidatedShare(
      {
        valid: false, isBlock: true, hash: 'ab'.repeat(32), error: 'Hash above target',
        solution: { prePoWHash: 'cd'.repeat(32), nonce: 42n, timestamp: 100n },
      },
      {
        ...defaults(),
        claim: vi.fn().mockResolvedValue(claimed),
        record: (valid, phase) => protection.recordShare('connection', '192.0.2.57', valid, phase),
      }
    );
    for (let block = 0; block < 20; block++) {
      await expect(submit(true)).resolves.toEqual({ error: 'Hash above target', disconnect: false });
    }
    await expect(submit(false)).resolves.toEqual({ error: 'Duplicate share', disconnect: false });
    let outcome = await submit(false);
    for (let replay = 0; replay < 20 && !outcome.disconnect; replay++) outcome = await submit(false);
    expect(outcome).toEqual({ error: 'Too many invalid shares', disconnect: true });
  });

  it('starts block delivery before an accounting failure', async () => {
    const handling = defaults();
    handling.claim.mockRejectedValue(new Error('database unavailable'));
    const solution = { prePoWHash: 'cd'.repeat(32), nonce: 42n, timestamp: 100n };
    await expect(handleValidatedShare({ ...result, isBlock: true, solution }, handling)).rejects.toThrow('database unavailable');
    expect(handling.submitBlock).toHaveBeenCalledTimes(1);
  });

  it('rate limits before consuming a claim', async () => {
    const handling = defaults();
    handling.record.mockReturnValue('Rate limit exceeded');
    await expect(handleValidatedShare(result, handling)).resolves.toEqual({ error: 'Rate limit exceeded', disconnect: true });
    expect(handling.claim).not.toHaveBeenCalled();
    expect(handling.record).toHaveBeenCalledTimes(1);
  });

  it.each([false, true])('records one duplicate verdict in protection (multiInstance=$0)', async (multiInstanceEnabled) => {
    const protection = new ConnectionProtection({ multiInstanceEnabled, maxSharesPerSecond: 100, maxInvalidSharesPercent: 100 });
    const limiter = new RedisRateLimiter({ maxSharesPerSecond: 100, maxInvalidSharesPercent: 100 });
    limiter.clearLocalCache();
    const handling = defaults();
    handling.claim.mockResolvedValue(false);
    const record = (valid: boolean, phase: 'all' | 'rate' | 'verdict') => multiInstanceEnabled
      ? protection.recordShareMultiInstance('connection', '192.0.2.55', valid, phase)
      : protection.recordShare('connection', '192.0.2.55', valid, phase);
    await expect(handleValidatedShare(result, { ...handling, record })).resolves.toEqual({ error: 'Duplicate share', disconnect: false });
    if (multiInstanceEnabled) {
      expect(await limiter.getStats('192.0.2.55')).toMatchObject({ totalShares: 1, invalidShares: 1, invalidPercent: 100 });
    }
    const strict = new ConnectionProtection({ maxSharesPerSecond: 100, maxInvalidSharesPercent: 50 });
    for (let count = 0; count < 10; count++) {
      const outcome = await handleValidatedShare(result, {
        ...handling,
        record: (valid, phase) => strict.recordShare('strict', '192.0.2.56', valid, phase),
      });
      if (count === 9) expect(outcome).toEqual({ error: 'Too many invalid shares', disconnect: true });
    }
  });
});
