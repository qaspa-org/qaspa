import { describe, expect, it } from 'vitest';
import { configSchema } from '../../src/config/schema';

describe('configuration defaults', () => {
  it('fills the sections that are left out', () => {
    const config = configSchema.parse({
      network: {},
      database: { url: 'postgresql://pool@localhost:5432/pool' },
      redis: { url: 'redis://localhost:6379' },
      pool: { address: 'qaspadev:test' },
      stratum: {},
      monitoring: {},
    });

    expect(config.rewards).toMatchObject({ strategy: 'PPLNS', poolFeePercent: 1 });
    expect(config.wallet.maxRetries).toBe(3);
    expect(config.payout.minPayoutAmount).toBe('100000000');
    expect(config.blocks.confirmationsRequired).toBe(100);
    expect(config.multiInstance.enabled).toBe(false);
  });
});
