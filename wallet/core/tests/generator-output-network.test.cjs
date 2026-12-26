// Build the Node WASM SDK (wasm/build-node), then run this file with node --test.
// KASPA_NODE_SDK can point to an alternate locally built Node package.
const assert = require('node:assert/strict');
const { resolve } = require('node:path');
const { test } = require('node:test');

const sdk = process.env.KASPA_NODE_SDK
    ? resolve(process.env.KASPA_NODE_SDK)
    : '../../../wasm/nodejs/kaspa';
const { Generator, PublicKey, RpcClient, UtxoContext, UtxoProcessor, payToAddressScript } = require(sdk);

const publicKey = new PublicKey('02dff1d77f2a671c5f36183726db2341be58feae1da2deced843240f7b502ba659');
const changeAddress = publicKey.toAddress('mainnet');
const amount = 100_000_000n;
const mainnet = { address: changeAddress.toString(), amount };
const testnet = { address: publicKey.toAddress('testnet').toString(), amount };
const raw = { scriptPublicKey: payToAddressScript(changeAddress), amount };
const wrongNetwork = /Payment output address does not match supplied network type/;
const settings = { entries: [], networkId: 'mainnet', changeAddress, priorityFee: 0n };

test('address outputs use the same network rule in single objects and arrays', () => {
    for (const outputs of [testnet, [testnet], [raw, testnet], { ...raw, ...testnet }]) {
        assert.throws(() => new Generator({ ...settings, outputs }), wrongNetwork);
    }

    for (const outputs of [mainnet, [mainnet], [raw, mainnet], raw]) {
        new Generator({ ...settings, outputs }).free();
    }

    // An invalid address-bearing payment must not silently become a raw output.
    assert.throws(() => new Generator({
        ...settings,
        outputs: { scriptPublicKey: raw.scriptPublicKey, address: testnet.address, value: amount },
    }));
});

test('the UTXO context supplies the effective network for fallback outputs', () => {
    const networkId = 'mainnet';
    const rpc = new RpcClient({ url: '127.0.0.1', networkId, encoding: 'borsh' });
    const processor = new UtxoProcessor({ rpc, networkId });
    const entries = new UtxoContext({ processor });
    const contextSettings = { ...settings, entries, networkId: 'testnet-11' };

    try {
        assert.throws(() => new Generator({ ...contextSettings, outputs: testnet }), wrongNetwork);
        new Generator({ ...contextSettings, outputs: mainnet }).free();
    } finally {
        entries.free();
        processor.free();
        rpc.free();
    }
});
