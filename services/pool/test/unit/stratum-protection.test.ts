import { beforeEach, describe, expect, it, vi } from 'vitest';
import { getRedis, isRedisInitialized } from '../../src/redis';
import { ConnectionProtection } from '../../src/stratum/protection';
import { redisBanList } from '../../src/stratum/redis-ban-list';

vi.mock('../../src/redis', () => ({
  getRedis: vi.fn(),
  isRedisInitialized: vi.fn(),
}));

vi.mock('../../src/utils/logger', () => ({
  default: { info: vi.fn(), warn: vi.fn() },
}));

const ip = '192.0.2.1';
const hGetAll = vi.fn();

describe('Stratum admission ban checks', () => {
  const protection = new ConnectionProtection({ multiInstanceEnabled: true });

  beforeEach(() => {
    vi.resetAllMocks();
    redisBanList.clearLocalCache();
    vi.mocked(getRedis).mockReturnValue({ hGetAll } as unknown as ReturnType<typeof getRedis>);
  });

  it('enforces a previously fetched remote ban after Redis becomes unavailable', async () => {
    vi.mocked(isRedisInitialized).mockReturnValue(true);
    hGetAll.mockResolvedValueOnce({
      reason: 'Rate limit exceeded',
      bannedAt: String(Date.now()),
      expiresAt: String(Date.now() + 60_000),
      bannedBy: 'other-instance',
    });
    await expect(protection.isBannedAsync(ip)).resolves.toBe(true);

    vi.mocked(isRedisInitialized).mockReturnValue(false);
    await expect(protection.isBannedAsync(ip)).resolves.toBe(true);
    expect(hGetAll).toHaveBeenCalledWith(`ban:${ip}`);
    expect(hGetAll).toHaveBeenCalledTimes(1);
  });

  it('rejects an inconclusive check when Redis is unavailable', async () => {
    vi.mocked(isRedisInitialized).mockReturnValue(false);
    await expect(protection.isBannedAsync(ip)).rejects.toThrow('Redis not ready');
  });

  it('propagates a failed Redis read to admission', async () => {
    vi.mocked(isRedisInitialized).mockReturnValue(true);
    const failure = new Error('Redis read failed');
    hGetAll.mockRejectedValueOnce(failure);
    await expect(protection.isBannedAsync(ip)).rejects.toBe(failure);
  });

  it('returns unbanned after a successful Redis miss', async () => {
    vi.mocked(isRedisInitialized).mockReturnValue(true);
    hGetAll.mockResolvedValueOnce({});
    await expect(protection.isBannedAsync(ip)).resolves.toBe(false);
  });

  it('keeps single-instance checks local', async () => {
    const singleInstance = new ConnectionProtection();
    await expect(singleInstance.isBannedAsync(ip)).resolves.toBe(false);
    expect(isRedisInitialized).not.toHaveBeenCalled();
  });
});
