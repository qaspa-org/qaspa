import { prisma } from '../core/infrastructure';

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
