import { ScheduledJob } from '../core';
import { prisma } from '../core/infrastructure';

// Jobs go stale at the next template and leave the caches within minutes, so a claim
// this old protects nothing. Without cleanup the table grows by one row per share.
const CLAIM_RETENTION_MS = 24 * 60 * 60 * 1000;

export async function checkAcceptedShareStore(): Promise<void> {
  await prisma.acceptedShareClaim.findFirst({ select: { powHash: true } });
}

/**
 * Claim the validated PoW hash across all pool instances. Text encodings and job
 * or connection IDs cannot change this hash for the same work.
 */
export async function claimAcceptedShare(hash: string): Promise<boolean> {
  const { count } = await prisma.acceptedShareClaim.createMany({
    data: [{ powHash: Buffer.from(hash, 'hex') }],
    skipDuplicates: true,
  });
  return count === 1;
}

export class AcceptedShareCleanupJob extends ScheduledJob {
  readonly jobName = 'AcceptedShareCleanupJob';
  readonly intervalMs = 60 * 60 * 1000;

  protected async execute(): Promise<void> {
    await prisma.acceptedShareClaim.deleteMany({
      where: { claimedAt: { lt: new Date(Date.now() - CLAIM_RETENTION_MS) } },
    });
  }
}
