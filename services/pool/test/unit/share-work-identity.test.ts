import { describe, expect, it } from 'vitest';
import { ShareValidator } from '../../src/stratum/shares';

describe('validated share identity', () => {
  it('uses the same PoW hash for equivalent work across validation paths and job IDs', async () => {
    const validator = new ShareValidator();
    const job = {
      prePoWHash: 'ab'.repeat(32),
      bits: 0x1d00ffff,
      timestamp: 1700000000000n,
      isStale: false,
    };
    validator.registerJob('first', job);
    validator.registerJob('second', { ...job });
    const submission = {
      jobId: 'first',
      nonce: '000000000000abcd',
      extranonce2: '',
      timestamp: '1700000000000',
    };

    const sync = validator.validateShare(submission, 1);
    const asyncResult = await validator.validateShareAsync(
      {
        jobId: 'second',
        extranonce1: '00000000',
        extranonce2: '0000',
        nonce: 'ABCD',
        timestamp: '0x' + job.timestamp.toString(16),
      },
      1
    );

    expect(sync.valid).toBe(true);
    expect(asyncResult.valid).toBe(true);
    if (!sync.valid || !asyncResult.valid) throw new Error('Expected validated work');
    expect(asyncResult.hash).toBe(sync.hash);
  });
});
