/**
 * Prisma Stealth Payout Repository
 *
 * Implements IPayoutRepository using Prisma ORM.
 */

import type { Prisma, StealthPayout as PrismaStealthPayout } from '@prisma/client';
import { PrismaBaseRepository } from '../../../../core/infrastructure';
import type { IPayoutRepository } from '../../domain/repositories';
import { StealthPayout } from '../../domain/entities';
import { StealthPayoutMapper } from '../mappers/stealth-payout.mapper';

type StealthPayoutWhereInput = Prisma.StealthPayoutWhereInput;

export class PrismaStealthPayoutRepository
  extends PrismaBaseRepository<StealthPayout, StealthPayoutWhereInput>
  implements IPayoutRepository
{
  private readonly mapper = new StealthPayoutMapper();

  protected get model(): typeof this.prisma.stealthPayout {
    return this.prisma.stealthPayout;
  }

  protected toDomain(record: PrismaStealthPayout): StealthPayout {
    return this.mapper.toDomain(record);
  }

  // ==========================================================================
  // IPayoutRepository Implementation
  // ==========================================================================

  /**
   * Find failed payouts eligible for retry
   */
  async findFailedForRetry(
    maxRetries: number,
    limit: number = 50
  ): Promise<StealthPayout[]> {
    const records = await this.model.findMany({
      where: {
        status: 'FAILED',
        reservationReleased: true,
        retryCount: { lt: maxRetries },
      },
      orderBy: { updatedAt: 'asc' },
      take: limit,
    });

    return records.map((r) => this.toDomain(r));
  }

  /**
   * Find broadcasting payouts
   */
  async findBroadcasting(limit: number = 50): Promise<StealthPayout[]> {
    const records = await this.model.findMany({
      where: { status: 'BROADCASTING' },
      orderBy: { createdAt: 'asc' },
      take: limit,
    });

    return records.map((r) => this.toDomain(r));
  }

  /**
   * Save payout (update)
   */
  async save(payout: StealthPayout): Promise<void> {
    await this.model.update({
      where: { id: payout.id },
      data: this.mapper.toPersistence(payout),
    });
  }

  /**
   * Count failed payouts
   */
  async countFailed(): Promise<number> {
    return this.model.count({
      where: { status: 'FAILED' },
    });
  }

  /**
   * Count failed payouts eligible for retry
   */
  async countRetryable(maxRetries: number): Promise<number> {
    return this.model.count({
      where: {
        status: 'FAILED',
        reservationReleased: true,
        retryCount: { lt: maxRetries },
      },
    });
  }

  // ==========================================================================
  // Additional Methods
  // ==========================================================================

  /**
   * Create new payout
   */
  async insert(payout: StealthPayout): Promise<StealthPayout> {
    const record = await this.model.create({
      data: this.mapper.toCreateInput(payout),
    });
    return this.toDomain(record);
  }

  /**
   * Find pending payouts
   */
  async findPending(limit: number = 50): Promise<StealthPayout[]> {
    const records = await this.model.findMany({
      where: { status: 'PENDING' },
      orderBy: { createdAt: 'asc' },
      take: limit,
    });

    return records.map((r) => this.toDomain(r));
  }

  /**
   * Find payouts by miner
   */
  async findByMiner(
    minerId: string,
    options?: { limit?: number; offset?: number }
  ): Promise<StealthPayout[]> {
    const records = await this.model.findMany({
      where: { minerId },
      orderBy: { createdAt: 'desc' },
      take: options?.limit,
      skip: options?.offset,
    });

    return records.map((r) => this.toDomain(r));
  }

  /**
   * Get total paid to miner
   */
  async getTotalPaidByMiner(minerId: string): Promise<bigint> {
    const result = await this.model.aggregate({
      where: {
        minerId,
        status: 'CONFIRMED',
      },
      _sum: { amount: true },
    });

    return result._sum.amount ?? 0n;
  }

  /**
   * Get payout statistics
   */
  async getStats(): Promise<{
    pending: number;
    broadcasting: number;
    confirmed: number;
    failed: number;
    totalPaid: bigint;
  }> {
    const [pending, broadcasting, confirmed, failed, totalResult] =
      await Promise.all([
        this.model.count({ where: { status: 'PENDING' } }),
        this.model.count({ where: { status: 'BROADCASTING' } }),
        this.model.count({ where: { status: 'CONFIRMED' } }),
        this.model.count({ where: { status: 'FAILED' } }),
        this.model.aggregate({
          where: { status: 'CONFIRMED' },
          _sum: { amount: true },
        }),
      ]);

    return {
      pending,
      broadcasting,
      confirmed,
      failed,
      totalPaid: totalResult._sum.amount ?? 0n,
    };
  }

  /**
   * Find confirmed payouts in transaction
   */
  async findByTransactionId(transactionId: string): Promise<StealthPayout[]> {
    const records = await this.model.findMany({
      where: { transactionId },
      orderBy: { outputIndex: 'asc' },
    });

    return records.map((r) => this.toDomain(r));
  }
}
