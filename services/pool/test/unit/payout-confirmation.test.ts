import { describe, expect, it, vi } from 'vitest';
import type { RpcClient } from 'kaspa-wasm';
import { KaspaWalletAdapter } from '../../src/wallet/infrastructure/kaspa-wallet.adapter';
import { WalletService } from '../../src/wallet/application/wallet.service';
import { TransactionStatus } from '../../src/wallet/domain/wallet.interface';

const { next } = vi.hoisted(() => ({ next: vi.fn() }));
vi.mock('kaspa-wasm', () => ({
  PrivateKey: class {
    toPublicKey() { return { toAddress: () => 'pool-address' }; }
  },
  Generator: class {
    next = next;
  },
}));

const config = { minPoolBalance: 0n, maxOutputsPerTx: 10, maxRetries: 2, retryDelayMs: 0 };
const sink = 'a'.repeat(64);
const txId = 'b'.repeat(64);
const blockHash = 'c'.repeat(64);
const output = { address: 'recipient', amount: 1000n };

describe('pool payout confirmation', () => {
  it('uses persisted acceptance evidence across adapter restarts and repeat reads', async () => {
    const getVirtualChainFromBlock = vi.fn().mockImplementation(({ startHash }) => Promise.resolve({
      addedChainBlockHashes: startHash === sink ? ['page-2'] : [blockHash],
      removedChainBlockHashes: [],
      acceptedTransactionIds: startHash === sink ? [] : [{ acceptingBlockHash: blockHash, acceptedTransactionIds: [txId] }],
    }));
    const rpc = {
      getVirtualChainFromBlock,
      getBlock: vi.fn().mockResolvedValue({ block: { header: { daaScore: 42n } } }),
    };

    for (let read = 0; read < 2; read++) {
      const wallet = new KaspaWalletAdapter(rpc as unknown as RpcClient, 'devnet', 'fixture', config);
      await expect(wallet.getTransactionInfo(txId, sink)).resolves.toEqual({
        txId, status: TransactionStatus.CONFIRMED, blockHash, blockDaaScore: 42n,
      });
    }
    expect(getVirtualChainFromBlock).toHaveBeenCalledTimes(4);
    getVirtualChainFromBlock.mockRejectedValueOnce(new Error('anchor pruned'));
    const wallet = new KaspaWalletAdapter(rpc as unknown as RpcClient, 'devnet', 'fixture', config);
    await expect(wallet.getTransactionInfo(txId, sink)).resolves.toMatchObject({
      status: TransactionStatus.PENDING,
    });
  });

  it('reserves before final submission and does not retry an ambiguous submission', async () => {
    const rpc = {
      getBlockDagInfo: vi.fn().mockResolvedValue({ sink }),
      getUtxosByAddresses: vi.fn().mockResolvedValue({ entries: [{}] }),
    };
    const wallet = new KaspaWalletAdapter(rpc as unknown as RpcClient, 'devnet', 'fixture', config);
    vi.spyOn(wallet, 'getSpendableUtxos').mockResolvedValue([{
      txId, outputIndex: 0, amount: 10000n, scriptPublicKey: '', blockDaaScore: 0n, isCoinbase: false,
    }]);

    const reserve = vi.fn().mockResolvedValue(undefined);
    const submit = vi.fn(async () => {
      expect(reserve).toHaveBeenCalledWith(txId, sink);
      throw new Error('connection dropped before reply');
    });
    next.mockReset().mockResolvedValueOnce({ id: txId, type: 'final', sign: vi.fn(), getUtxoEntries: () => [], submit });

    const service = new WalletService(wallet, config);
    await expect(service.sendPayoutWithRetry([output, output], 2, reserve)).resolves.toMatchObject({
      success: false, error: 'connection dropped before reply',
    });
    expect(reserve).toHaveBeenCalledTimes(1);
    expect(submit).toHaveBeenCalledTimes(1);
    expect(next).toHaveBeenCalledTimes(1);

    // A failed reservation must never reach the network.
    reserve.mockRejectedValueOnce(new Error('reservation write failed'));
    next.mockResolvedValueOnce({ id: txId, type: 'final', sign: vi.fn(), getUtxoEntries: () => [], submit });
    await expect(service.sendPayoutWithRetry([output], 2, reserve)).resolves.toMatchObject({
      success: false, error: 'reservation write failed',
    });
    expect(submit).toHaveBeenCalledTimes(1);
  });
});
