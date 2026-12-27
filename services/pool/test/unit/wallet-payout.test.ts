import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { RpcClient } from 'kaspa-wasm';
import { WalletService } from '../../src/wallet/application/wallet.service';
import { KaspaWalletAdapter } from '../../src/wallet/infrastructure/kaspa-wallet.adapter';

const sdk = vi.hoisted(() => ({ next: vi.fn(), build: vi.fn() }));

vi.mock('kaspa-wasm', () => ({
  PrivateKey: class {
    toPublicKey() {
      return { toAddress: () => 'pool-address' };
    }
  },
  Generator: class {
    constructor() { sdk.build(); }
    next = sdk.next;
  },
}));

const config = {
  minPoolBalance: 0n,
  maxOutputsPerTx: 10,
  maxRetries: 2,
  retryDelayMs: 0,
};
const outputs = [{ address: 'recipient', amount: 1_000n }];
const txId = 'a'.repeat(64);

function setupWallet() {
  const rpc = {
    getUtxosByAddresses: vi.fn().mockResolvedValue({ entries: [{ amount: 10_000n }] }),
    getBlockDagInfo: vi.fn().mockResolvedValue({ virtualDaaScore: 10n, sink: 'b'.repeat(64) }),
  };
  const adapter = new KaspaWalletAdapter(rpc as unknown as RpcClient, 'devnet', 'unused', config);
  return { rpc, wallet: new WalletService(adapter, config) };
}

function pending(submit: () => Promise<string>, type = 'final') {
  return { id: txId, type, feeAmount: 1n, sign: vi.fn(), getUtxoEntries: () => [], submit };
}

describe('payout submission', () => {
  beforeEach(() => vi.resetAllMocks());

  it('records the signed transaction before submit and never rebuilds after a lost response', async () => {
    const reserve = vi.fn().mockResolvedValue(undefined);
    const submit = vi.fn(async () => {
      expect(reserve).toHaveBeenCalledWith(txId, 'b'.repeat(64));
      throw new Error('RPC disconnected');
    });
    const payment = pending(submit);
    sdk.next.mockResolvedValueOnce(payment);
    const { wallet } = setupWallet();

    expect(await wallet.sendPayoutWithRetry(outputs, undefined, reserve)).toMatchObject({
      success: false,
      submissionStarted: true,
      error: 'RPC disconnected',
    });
    expect(payment.sign.mock.invocationCallOrder[0]).toBeLessThan(reserve.mock.invocationCallOrder[0]);
    expect(submit).toHaveBeenCalledTimes(1);
    expect(sdk.build).toHaveBeenCalledTimes(1);
  });

  it('does not submit a final payment if recording its ID fails', async () => {
    const reserve = vi.fn().mockRejectedValue(new Error('database disconnected'));
    const submit = vi.fn();
    sdk.next.mockResolvedValueOnce(pending(submit));
    const { wallet } = setupWallet();

    expect(await wallet.sendPayoutWithRetry(outputs, undefined, reserve)).toMatchObject({
      success: false,
      submissionStarted: true,
    });
    expect(reserve).toHaveBeenCalledTimes(1);
    expect(submit).not.toHaveBeenCalled();
    expect(sdk.build).toHaveBeenCalledTimes(1);
  });

  it('retries a read failure before constructing or submitting a payment', async () => {
    const { wallet, rpc } = setupWallet();
    rpc.getUtxosByAddresses.mockRejectedValueOnce(new Error('read failed'));
    const reserve = vi.fn().mockResolvedValue(undefined);
    sdk.next.mockResolvedValueOnce(pending(async () => txId));

    expect(await wallet.sendPayoutWithRetry(outputs, undefined, reserve)).toMatchObject({
      success: true,
      txId,
    });
    expect(rpc.getUtxosByAddresses).toHaveBeenCalledTimes(3);
    expect(reserve).toHaveBeenCalledTimes(1);
  });

  it('never restarts the generator after a compound submission', async () => {
    const submit = vi.fn().mockResolvedValue(txId);
    sdk.next.mockResolvedValueOnce(pending(submit, 'batch')).mockRejectedValueOnce(new Error('generator failed'));
    const reserve = vi.fn();
    const { wallet } = setupWallet();

    expect(await wallet.sendPayoutWithRetry(outputs, undefined, reserve)).toMatchObject({
      success: false,
      submissionStarted: true,
    });
    expect(sdk.build).toHaveBeenCalledTimes(1);
    expect(reserve).not.toHaveBeenCalled();
  });
});
