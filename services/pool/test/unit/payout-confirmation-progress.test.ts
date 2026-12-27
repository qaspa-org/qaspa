import { describe, expect, it, vi } from 'vitest';
import type { RpcClient } from 'kaspa-wasm';
import { KaspaWalletAdapter } from '../../src/wallet/infrastructure/kaspa-wallet.adapter';
import { WalletService } from '../../src/wallet/application/wallet.service';
import { PayoutProcessor } from '../../src/treasury/payout';
import { TransactionStatus } from '../../src/wallet/domain/wallet.interface';

const repository = vi.hoisted(() => ({ tracked: vi.fn(), settle: vi.fn(), miners: vi.fn() }));
vi.mock('../../src/stealth/repository', () => ({
  getTrackedPayoutBatches: repository.tracked,
  settlePayoutBatch: repository.settle,
  getStealthMinersWithBalance: repository.miners,
  reservePayoutBatch: vi.fn(),
  getPendingStealthPayouts: vi.fn(),
}));
vi.mock('kaspa-wasm', () => ({
  PrivateKey: class { toPublicKey() { return { toAddress: () => 'pool-address' }; } },
  Generator: class {},
}));

const config = { minPoolBalance: 0n, maxOutputsPerTx: 10, maxRetries: 2, retryDelayMs: 0 };
const anchor = 'a'.repeat(64);
const txId = 'b'.repeat(64);
const blockHash = 'c'.repeat(64);
const cursor = (page: number) => (page + 4096).toString(16).padStart(64, '0');
const page = (next: string[], accepted = false, removed: string[] = []) => ({
  addedChainBlockHashes: next,
  removedChainBlockHashes: removed,
  acceptedTransactionIds: accepted ? [{ acceptingBlockHash: blockHash, acceptedTransactionIds: [txId] }] : [],
});
const walletFor = (rpc: object) => new KaspaWalletAdapter(rpc as RpcClient, 'devnet', 'fixture', config);
const getBlock = () => vi.fn().mockResolvedValue({ block: { header: { daaScore: 42n } } });

describe('bounded payout confirmation progress', () => {
  it('settles a shared transaction accepted on page 65 exactly once across two polls', async () => {
    const getVirtualChainFromBlock = vi.fn(async ({ startHash }: { startHash: string }) => {
      const previous = startHash === anchor ? 0 : Number.parseInt(startHash, 16) - 4096;
      return page([cursor(previous + 1)], previous === 64);
    });
    const adapter = walletFor({ getVirtualChainFromBlock, getBlock: getBlock() });
    let settled = false;
    repository.tracked.mockImplementation(async () => settled ? [] : [{
      transactionId: txId, confirmationAnchor: anchor, _min: { createdAt: new Date() },
    }]);
    repository.settle.mockReset().mockImplementation(async () => { settled = true; return 2; });
    const processor = new PayoutProcessor(
      {} as ConstructorParameters<typeof PayoutProcessor>[0],
      {} as ConstructorParameters<typeof PayoutProcessor>[1],
      { minPayoutAmount: 1000n, maxAmountPerTx: 10000n, maxOutputsPerTx: 10,
        maxRetries: 2, payoutIntervalMs: 1000, confirmationIntervalMs: 1000, payoutTimeoutMs: 3600000 },
      new WalletService(adapter, config),
    );

    await processor['checkConfirmations']();
    expect(getVirtualChainFromBlock).toHaveBeenCalledTimes(64);
    expect(repository.settle).not.toHaveBeenCalled();
    await processor['checkConfirmations']();
    expect(getVirtualChainFromBlock).toHaveBeenCalledTimes(65);
    expect(getVirtualChainFromBlock.mock.calls[64][0].startHash).toBe(cursor(64));
    expect(repository.settle).toHaveBeenCalledTimes(1);
    expect(repository.settle).toHaveBeenCalledWith(txId, anchor, blockHash, 42n);
    await processor['checkConfirmations']();
    expect(repository.settle).toHaveBeenCalledTimes(1);
  });

  it('discards a removed continuation and rescans the replacement prefix', async () => {
    const getVirtualChainFromBlock = vi.fn(async ({ startHash }: { startHash: string }) => {
      const previous = startHash === anchor ? 0 : Number.parseInt(startHash, 16) - 4096;
      return page([cursor(previous + 1)]);
    });
    const rpc = { getVirtualChainFromBlock, getBlock: getBlock() };
    const wallet = walletFor(rpc);
    await expect(wallet.getTransactionInfo(txId, anchor)).resolves.toMatchObject({ status: TransactionStatus.PENDING });
    // Even an apparent acceptance in a discontinuous response cannot skip the rescan.
    getVirtualChainFromBlock.mockResolvedValueOnce(page([blockHash], true, [cursor(64)]));
    await expect(wallet.getTransactionInfo(txId, anchor)).resolves.toMatchObject({ status: TransactionStatus.PENDING });
    expect(rpc.getBlock).not.toHaveBeenCalled();
    // The original anchor may itself be off-chain. Its replacement path is valid.
    getVirtualChainFromBlock.mockResolvedValueOnce(page([blockHash], true, [anchor]));
    await expect(wallet.getTransactionInfo(txId, anchor)).resolves.toMatchObject({ status: TransactionStatus.CONFIRMED });
    expect(getVirtualChainFromBlock.mock.calls.at(-1)?.[0].startHash).toBe(anchor);
  });

  it('bounds retained scans without evicting active progress when capacity is full', async () => {
    const getVirtualChainFromBlock = vi.fn().mockResolvedValue(page([blockHash], true));
    const wallet = walletFor({ getVirtualChainFromBlock, getBlock: getBlock() });
    for (let id = 1; id <= 1024; id++) {
      wallet['confirmationScans'].set(`${id.toString(16).padStart(64, '0')}:${anchor}`, {
        cursor: cursor(64), expiresAt: Date.now() + 3600000,
      });
    }
    await expect(wallet.getTransactionInfo(txId, anchor)).resolves.toMatchObject({ status: TransactionStatus.PENDING });
    expect(wallet['confirmationScans'].size).toBe(1024);
    expect(getVirtualChainFromBlock).not.toHaveBeenCalled();

    // An existing scan reaches the tip, freeing admission for the waiting batch.
    getVirtualChainFromBlock.mockResolvedValueOnce(page([]));
    await wallet.getTransactionInfo('1'.padStart(64, '0'), anchor);
    expect(getVirtualChainFromBlock.mock.calls[0][0].startHash).toBe(cursor(64));
    await expect(wallet.getTransactionInfo(txId, anchor)).resolves.toMatchObject({ status: TransactionStatus.CONFIRMED });
    expect(wallet['confirmationScans'].size).toBe(1023);
  });

  it('expires idle progress and isolates changed durable anchors', async () => {
    vi.useFakeTimers();
    try {
      const getVirtualChainFromBlock = vi.fn(async ({ startHash }: { startHash: string }) =>
        page([startHash === anchor || startHash === blockHash ? cursor(1) : cursor(Number.parseInt(startHash, 16) - 4095)])
      );
      const wallet = walletFor({ getVirtualChainFromBlock, getBlock: getBlock() });
      await wallet.getTransactionInfo(txId, anchor);
      getVirtualChainFromBlock.mockClear();
      await wallet.getTransactionInfo(txId, blockHash);
      expect(getVirtualChainFromBlock.mock.calls[0][0].startHash).toBe(blockHash);
      vi.advanceTimersByTime(3600001);
      getVirtualChainFromBlock.mockClear();
      await wallet.getTransactionInfo(txId, anchor);
      expect(getVirtualChainFromBlock.mock.calls[0][0].startHash).toBe(anchor);
    } finally {
      vi.useRealTimers();
    }
  });

  it('leaves out balances below the dust limit, which the wallet would refuse with the whole batch', async () => {
    repository.miners.mockReset().mockResolvedValue([]);
    const processor = (minPayoutAmount: bigint) => new PayoutProcessor(
      {} as ConstructorParameters<typeof PayoutProcessor>[0],
      {} as ConstructorParameters<typeof PayoutProcessor>[1],
      { minPayoutAmount, maxAmountPerTx: 10000n, maxOutputsPerTx: 10,
        maxRetries: 2, payoutIntervalMs: 1000, confirmationIntervalMs: 1000, payoutTimeoutMs: 3600000 },
    );
    await processor(1n).processPayouts();
    await processor(1000n).processPayouts();
    expect(repository.miners.mock.calls).toEqual([[546n], [1000n]]);
  });
});
