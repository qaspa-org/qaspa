import { describe, expect, it, vi } from 'vitest';
import { ShareValidator } from '../../src/stratum/shares';
import { JobManager } from '../../src/stratum/jobs';
import type { Block } from '../../src/network/types';

vi.mock('../../src/stratum/pow', () => ({
  PowValidator: class {
    validateShare() { return { valid: false, isBlock: true, hash: 'ab'.repeat(32) }; }
    computePrePoWHash(header: { hashMerkleRoot: string }) { return header.hashMerkleRoot; }
  },
  bitsToTarget: () => 1n,
}));

const block = (root: string): Block => ({
  header: {
    version: 1, parentsByLevel: [], hashMerkleRoot: root, acceptedIdMerkleRoot: '', utxoCommitment: '',
    timestamp: 10n, bits: 1, nonce: 0n, daaScore: 0n, blueWork: '', blueScore: 0n, pruningPoint: '',
  },
  transactions: [],
});

describe('verified block solutions', () => {
  it.each([false, true])('preserves network work when the share target is missed (async=$0)', async (asyncPath) => {
    const validator = new ShareValidator();
    validator.registerJob('job', { prePoWHash: 'cd', bits: 1, timestamp: 10n, isStale: false });
    const submission = { jobId: 'job', nonce: '000000000000002a', extranonce2: '', timestamp: '100' };
    const result = asyncPath
      ? await validator.validateShareAsync(submission, 512)
      : validator.validateShare(submission, 512);
    expect(result).toMatchObject({
      valid: false, isBlock: true,
      solution: { prePoWHash: 'cd', nonce: 42n, timestamp: 100n },
    });
  });

  it('retains the matching job template and applies the verified nonce and timestamp', () => {
    const manager = new JobManager();
    const original = block('first');
    const job = manager.createJob({ block: original, isSynced: true, timestamp: 0 });
    const current = block('second');
    manager.createJob({ block: current, isSynced: true, timestamp: 0 });
    const solved = manager.resolveSolvedBlock(job.jobId, { prePoWHash: 'first', nonce: 42n, timestamp: 100n }, current);
    expect(solved?.header).toMatchObject({ hashMerkleRoot: 'first', nonce: 42n, timestamp: 100n });
    expect(original.header).toMatchObject({ nonce: 0n, timestamp: 10n });
    expect(solved?.transactions).toBe(original.transactions);
  });

  it('uses a matching current template for remote work and refuses a mismatched or missing template', () => {
    const manager = new JobManager();
    const solution = { prePoWHash: 'remote', nonce: 42n, timestamp: 100n };
    expect(manager.resolveSolvedBlock('remote-id', solution, block('remote'))?.header.nonce).toBe(42n);
    expect(manager.resolveSolvedBlock('remote-id', solution, block('other'))).toBeUndefined();
    expect(manager.resolveSolvedBlock('remote-id', solution)).toBeUndefined();
  });
});
