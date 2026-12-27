import { describe, expect, it, vi } from 'vitest';
import type { RpcClient } from 'kaspa-wasm';
import { KaspaWalletAdapter } from '../../src/wallet/infrastructure/kaspa-wallet.adapter';
import { WalletService } from '../../src/wallet/application/wallet.service';

const { next } = vi.hoisted(() => ({ next: vi.fn() }));
vi.mock('kaspa-wasm', () => ({
  Generator: class { next = next; },
  PrivateKey: class {
    toPublicKey() { return { toAddress: () => 'fixture-wallet' }; }
  },
}));

const config = { minPoolBalance: 0n, maxOutputsPerTx: 2, maxRetries: 5, retryDelayMs: 0 };
const transactionId = 'a'.repeat(64);
const anchor = 'b'.repeat(64);

describe('stealth payout wallet', () => {
  it('persists the final payment identity before a single submission attempt', async () => {
    const reserve = vi.fn().mockResolvedValue(undefined);
    const submit = vi.fn().mockImplementation(async () => {
      expect(reserve).toHaveBeenCalledTimes(1);
      expect(reserve).toHaveBeenCalledWith(transactionId, anchor);
      throw new Error('response lost');
    });
    next.mockReset().mockResolvedValueOnce({
      type: 'final', id: transactionId, paymentAmount: 10_000n, feeAmount: 5n,
      sign: vi.fn(), getUtxoEntries: () => [], submit,
    });
    const rpc = {
      getUtxosByAddresses: async () => ({ entries: [{}] }),
      getBlockDagInfo: async () => ({ sink: anchor }),
    } as unknown as RpcClient;
    const adapter = new KaspaWalletAdapter(rpc, 'devnet', 'fixture-key', config);
    vi.spyOn(adapter, 'getSpendableUtxos').mockResolvedValue([
      { amount: 20_000n, txId: 'funding', outputIndex: 0, scriptPublicKey: '', isCoinbase: false, blockDaaScore: 0n },
    ]);
    const wallet = new WalletService(adapter, config);

    const result = await wallet.sendPayoutWithRetry([
      { address: '', amount: 10_000n, scriptPublicKey: 'ff', isStealth: true },
    ], undefined, reserve);
    expect(result).toMatchObject({ success: false, error: 'response lost' });
    expect(submit).toHaveBeenCalledTimes(1);
    expect(next).toHaveBeenCalledTimes(1);
  });

  it('finds exact acceptance after restart, across virtual chain pages', async () => {
    const acceptingBlockHash = 'c'.repeat(64);
    const cursor = 'd'.repeat(64);
    const rpc = {
      getVirtualChainFromBlock: vi.fn()
        .mockResolvedValueOnce({ addedChainBlockHashes: [cursor], removedChainBlockHashes: [], acceptedTransactionIds: [] })
        .mockResolvedValueOnce({
          addedChainBlockHashes: [acceptingBlockHash], removedChainBlockHashes: [],
          acceptedTransactionIds: [{ acceptingBlockHash, acceptedTransactionIds: [transactionId] }],
        }),
      getBlock: vi.fn().mockResolvedValue({ block: { header: { daaScore: 27n } } }),
    };
    const adapter = new KaspaWalletAdapter(rpc as unknown as RpcClient, 'devnet', 'fixture-key', config);
    await expect(adapter.getTransactionInfo(transactionId, anchor))
      .resolves.toMatchObject({ blockHash: acceptingBlockHash, blockDaaScore: 27n });
    expect(rpc.getVirtualChainFromBlock).toHaveBeenNthCalledWith(1, { startHash: anchor, includeAcceptedTransactionIds: true, minConfirmationCount: 100 });
    expect(rpc.getVirtualChainFromBlock).toHaveBeenNthCalledWith(2, { startHash: cursor, includeAcceptedTransactionIds: true, minConfirmationCount: 100 });
  });
});
