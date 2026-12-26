import { describe, expect, it, vi } from 'vitest';
import { RedisRateLimiter } from '../../src/stratum/redis-rate-limiter';
import { getRedis } from '../../src/redis';

vi.mock('../../src/redis', () => ({ isRedisInitialized: () => true, getRedis: vi.fn() }));

describe('shared share verdict counters', () => {
  it('counts admission once and records only the final invalid verdict across instances', async () => {
    const sets = new Map<string, Set<string>>();
    const members = (key: string) => {
      if (!sets.has(key)) sets.set(key, new Set());
      return sets.get(key)!;
    };
    const redis = {
      multi() {
        const results: unknown[] = [];
        const multi = {
          zRemRangeByScore() { results.push(0); return multi; },
          zAdd(key: string, item: { value: string }) { members(key).add(item.value); results.push(1); return multi; },
          expire() { results.push(1); return multi; },
          zCard(key: string) { results.push(members(key).size); return multi; },
          async execAsPipeline() { return results; },
        };
        return multi;
      },
    };
    vi.mocked(getRedis).mockReturnValue(redis as unknown as ReturnType<typeof getRedis>);
    const first = new RedisRateLimiter({ maxSharesPerSecond: 10, maxInvalidSharesPercent: 100 });
    const second = new RedisRateLimiter({ maxSharesPerSecond: 10, maxInvalidSharesPercent: 100 });
    expect(await first.recordShare('192.0.2.1', true, 'rate')).toMatchObject({ totalShares: 1, invalidShares: 0 });
    expect(await first.recordShare('192.0.2.1', false, 'verdict')).toMatchObject({ totalShares: 1, invalidShares: 1 });
    expect(await second.recordShare('192.0.2.1', true, 'rate')).toMatchObject({ totalShares: 2, invalidShares: 1 });
    expect(await second.recordShare('192.0.2.1', true, 'verdict')).toMatchObject({ totalShares: 2, invalidShares: 1 });
  });
});
