import { PendingTransaction, payToAddressScript, type RpcClient } from 'kaspa-wasm';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { KaspaWalletAdapter } from '../../src/wallet/infrastructure/kaspa-wallet.adapter';

// Uses the real transaction generator: only the node is simulated.
const config = { minPoolBalance: 0n, maxOutputsPerTx: 10, maxRetries: 0, retryDelayMs: 0 };
const QAS = 100_000_000n;
const VIRTUAL_DAA_SCORE = 5000n;

function createWallet(utxos: { id: string; isCoinbase?: boolean; blockDaaScore?: bigint }[]) {
  let entries: unknown[] = [];
  const rpc = {
    getUtxosByAddresses: vi.fn(async () => ({ entries })),
    getBlockDagInfo: vi.fn().mockResolvedValue({ sink: 'a'.repeat(64), virtualDaaScore: VIRTUAL_DAA_SCORE }),
  };
  const wallet = new KaspaWalletAdapter(rpc as unknown as RpcClient, 'devnet', '01'.repeat(32), config);
  const address = wallet.getAddress();
  entries = utxos.map(({ id, isCoinbase = false, blockDaaScore = 0n }) => ({
    address,
    outpoint: { transactionId: id.repeat(64), index: 0 },
    amount: 10n * QAS,
    scriptPublicKey: payToAddressScript(address),
    blockDaaScore,
    isCoinbase,
  }));

  const spent: string[][] = [];
  vi.spyOn(PendingTransaction.prototype, 'submit').mockImplementation(async function (this: PendingTransaction) {
    spent.push((this.getUtxoEntries() as { outpoint: { transactionId: string } }[])
      .map((entry) => entry.outpoint.transactionId[0]));
    return this.id;
  });
  return { wallet, spent, output: { address, amount: 5n * QAS } };
}

describe('payout transaction inputs', () => {
  afterEach(() => vi.restoreAllMocks());

  it('does not spend the inputs of the previous batch again before the node accepts it', async () => {
    const { wallet, spent, output } = createWallet(['1', '2', '3', '4'].map((id) => ({ id })));
    const reserve = vi.fn().mockResolvedValue(undefined);

    await expect(wallet.sendTransaction([output], 0n, reserve)).resolves.toMatchObject({ success: true });
    await expect(wallet.sendTransaction([output], 0n, reserve)).resolves.toMatchObject({ success: true });
    expect(new Set(spent.flat()).size).toBe(spent.flat().length);

    // With nothing left to spend the payout fails before it reserves any balance.
    let sent = true;
    for (let batch = 0; batch < 5 && sent; batch++) {
      sent = (await wallet.sendTransaction([output], 0n, reserve)).success;
    }
    expect(sent).toBe(false);
    expect(new Set(spent.flat()).size).toBe(spent.flat().length);
    expect(reserve).toHaveBeenCalledTimes(spent.length);
  });

  it('does not spend coinbase outputs the public networks still treat as immature', async () => {
    const { wallet, spent, output } = createWallet([
      { id: '1', isCoinbase: true, blockDaaScore: VIRTUAL_DAA_SCORE - 999n },
      { id: '2', isCoinbase: true, blockDaaScore: VIRTUAL_DAA_SCORE - 1000n },
    ]);
    const reserve = vi.fn().mockResolvedValue(undefined);

    await expect(wallet.sendTransaction([output], 0n, reserve)).resolves.toMatchObject({ success: true });
    expect(spent).toEqual([['2']]);
  });
});
