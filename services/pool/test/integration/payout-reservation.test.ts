import { randomUUID } from 'node:crypto';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Config } from '../../src/config/schema';
import { prisma } from '../../src/core/infrastructure';
import type { NetworkAdapter } from '../../src/network/types';
import {
  settlePayoutBatch,
  failStealthPayout,
  getStealthMinersWithBalance,
  reservePayoutBatch,
  updateMinerBalance,
} from '../../src/stealth/repository';
import { PayoutProcessor, type PayoutConfig } from '../../src/treasury/payout';
import { WalletService } from '../../src/wallet/application/wallet.service';
import { TransactionStatus, type Wallet, type WalletConfig } from '../../src/wallet/domain/wallet.interface';

vi.mock('../../src/stealth/output', () => ({
  createStealthOutput: (_address: unknown, amount: bigint) => ({
    amount,
    scriptPublicKey: { version: 16, script: '00' },
    ephemeral: {
      ephemeralPubkey: new Uint8Array(33),
      destinationPubkey: new Uint8Array(32),
      viewTag: 0,
    },
  }),
}));

// Run against a dedicated database with the pool migrations applied.
describe.runIf(process.env.POOL_PAYOUT_DB_TEST === '1')('stealth payout reservations', () => {
  const minerIds: string[] = [];
  const amount = 1_000_000n;
  const newMiner = async () => {
    const minerId = randomUUID();
    minerIds.push(minerId);
    await prisma.miner.create({
      data: {
        minerId, balance: amount, isStealth: true,
        stealthScanPubkey: new Uint8Array(32), stealthSpendPubkey: new Uint8Array(32),
      },
    });
    return minerId;
  };

  afterEach(async () => {
    await prisma.stealthPayout.deleteMany({ where: { minerId: { in: minerIds } } });
    await prisma.miner.deleteMany({ where: { minerId: { in: minerIds } } });
    minerIds.length = 0;
  });

  it('holds an unacknowledged payment across new processor instances and settles the credit only once', async () => {
    const minerId = await newMiner();
    const secondMiner = await newMiner();
    const txId = 'a'.repeat(64);
    const sendTransaction = vi.fn<Wallet['sendTransaction']>().mockImplementation(async (_outputs, _fee, reserve) => {
      await reserve?.(txId, 'b'.repeat(64));
      const records = await prisma.stealthPayout.findMany({
        where: { transactionId: txId }, orderBy: { outputIndex: 'asc' },
      });
      expect(records).toMatchObject([
        { status: 'BROADCASTING', outputIndex: 0, amount },
        { status: 'BROADCASTING', outputIndex: 1, amount },
      ]);
      return { success: false, error: 'Submission acknowledgement lost' };
    });
    const getTransactionInfo = vi.fn<Wallet['getTransactionInfo']>().mockResolvedValue(null);
    const wallet = new WalletService({
      sendTransaction, getTransactionInfo, getSpendableBalance: async () => 10n * amount,
    } as unknown as Wallet, { minPoolBalance: 0n, retryDelayMs: 0 } as WalletConfig);
    const payoutConfig: PayoutConfig = {
      minPayoutAmount: amount, maxAmountPerTx: 10n * amount, maxOutputsPerTx: 10,
      payoutIntervalMs: 10_000, confirmationIntervalMs: 1_000, maxRetries: 1, payoutTimeoutMs: 0,
    };

    const processor = () => new PayoutProcessor({} as NetworkAdapter, {} as Config, payoutConfig, wallet);
    await processor().processPayouts();
    expect(sendTransaction).toHaveBeenCalledTimes(1);

    const restarted = processor();
    await restarted['checkConfirmations']();
    await restarted.processPayouts();
    expect(sendTransaction).toHaveBeenCalledTimes(1);

    // Later earnings must survive settlement of the original payout.
    await updateMinerBalance(minerId, amount);
    getTransactionInfo.mockResolvedValue({ txId, status: TransactionStatus.CONFIRMED, blockHash: 'c'.repeat(64), blockDaaScore: 42n });
    await Promise.all([restarted['checkConfirmations'](), processor()['checkConfirmations']()]);
    expect(await prisma.miner.findUnique({ where: { minerId } })).toMatchObject({
      balance: amount, totalPaid: amount,
    });
    expect(await prisma.miner.findUnique({ where: { minerId: secondMiner } })).toMatchObject({
      balance: 0n, totalPaid: amount,
    });
  });

  it('allows only one worker to reserve a credit and releases it on definitive failure', async () => {
    const minerId = await newMiner();
    const payout = {
      minerId, workerName: 'worker', amount,
      ephemeral: { ephemeralPubkey: new Uint8Array(33), destinationPubkey: new Uint8Array(32), viewTag: 0 },
    };
    const reservations = await Promise.allSettled([
      reservePayoutBatch('first', 'anchor', [payout]),
      reservePayoutBatch('second', 'anchor', [payout]),
    ]);
    expect(reservations.map(result => result.status).sort()).toEqual(['fulfilled', 'rejected']);
    const record = await prisma.stealthPayout.findFirstOrThrow({ where: { minerId } });

    // Pre-upgrade PENDING records without a transaction ID must also hold the balance.
    await prisma.stealthPayout.update({
      where: { id: record.id }, data: { status: 'PENDING', transactionId: null },
    });
    expect(await getStealthMinersWithBalance(amount)).not.toEqual(expect.arrayContaining([
      expect.objectContaining({ minerId }),
    ]));
    await expect(reservePayoutBatch('third', 'anchor', [payout])).rejects.toThrow('unresolved payout');
    await prisma.stealthPayout.update({
      where: { id: record.id }, data: { status: 'BROADCASTING', transactionId: record.transactionId },
    });

    await failStealthPayout(record.id, 'Definitively failed');
    await settlePayoutBatch(record.transactionId!, 'anchor', '', 0n);
    expect(await prisma.miner.findUnique({ where: { minerId } })).toMatchObject({
      balance: amount, totalPaid: 0n,
    });
    // Only operator-verified cancellation releases an uncertain failure.
    await prisma.stealthPayout.update({ where: { id: record.id }, data: { status: 'CANCELLED' } });
    await expect(reservePayoutBatch('replacement', 'anchor', [payout])).resolves.toBeUndefined();
  });
});
