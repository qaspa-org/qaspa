// Compile against the actual Node SDK declarations and run against a fresh local simnet.
import assert = require("node:assert/strict");
import { execFileSync } from "node:child_process";

globalThis.WebSocket = require("websocket").w3cwebsocket;
const { RpcClient, Encoding, Header, PublicKey, NetworkType, Transaction }: typeof import("../../../../nodejs/kaspa") =
    require("../../../../nodejs/kaspa");

async function main() {
    const rpc = new RpcClient({
        url: "ws://127.0.0.1:19520",
        encoding: Encoding.Borsh,
        networkId: "simnet",
    });
    try {
        await rpc.connect();
        const flags = { includeOrphanPool: false, filterTransactionPool: false };
        const entries = await rpc.getMempoolEntries(flags);
        assert.deepEqual(entries.mempoolEntries, []);
        const grouped = await rpc.getMempoolEntriesByAddresses({ addresses: [], ...flags });
        assert.deepEqual(grouped.entries, []);

        // Both booleans are required by the public TS declarations and runtime.
        await assert.rejects(async () => {
            // @ts-expect-error missing required filterTransactionPool
            await rpc.getMempoolEntries({ includeOrphanPool: false });
        });
        await assert.rejects(async () => {
            // @ts-expect-error missing required includeOrphanPool
            await rpc.getMempoolEntriesByAddresses({ addresses: [], filterTransactionPool: false });
        });

        // Build two blocks using simnet's existing simulated PoW profile. Wait
        // for the actual virtual sink, rather than assuming submitBlock updates it.
        const payAddress = new PublicKey(
            "dff1d77f2a671c5f36183726db2341be58feae1da2deced843240f7b502ba659",
        ).toAddress(NetworkType.Simnet);
        const assertCoinbaseRejected = async (client: InstanceType<typeof RpcClient>, coinbase: InstanceType<typeof Transaction>) => {
            assert.equal(coinbase.is_coinbase(), true);
            const rejection = /coinbase transaction [a-f0-9]{64} cannot be added to the mempool/;
            for (const allowOrphan of [false, true]) {
                await assert.rejects(() => client.submitTransaction({ transaction: coinbase, allowOrphan }),
                    error => rejection.test(String(error)));
            }
            await assert.rejects(() => client.submitTransactionReplacement({ transaction: coinbase }),
                error => rejection.test(String(error)));
            assert.deepEqual((await client.getMempoolEntries({ includeOrphanPool: true, filterTransactionPool: false })).mempoolEntries, []);
        };
        const submitFixtureBlock = async () => {
            const { block } = await rpc.getBlockTemplate({ payAddress });
            await assertCoinbaseRejected(rpc, new Transaction(block.transactions[0]));
            const hash = new Header(block.header).finalize();
            const { report } = await rpc.submitBlock({ block, allowNonDAABlocks: false });
            assert.equal(report.type, "success");
            const deadline = Date.now() + 5_000;
            while (true) {
                const { sink } = await rpc.getBlockDagInfo();
                if (sink === hash) break;
                assert.ok(Date.now() < deadline, "submitted simnet block did not become the sink");
                await new Promise(resolve => setTimeout(resolve, 100));
            }
            return { hash, block };
        };

        // Execute the shipped CLI against the same locally submitted block.
        const runRewardExample = (hash: string) => {
            const output = execFileSync(
                process.execPath,
                [
                    require.resolve("../../javascript/general/get-block-reward.js"),
                    "ws://127.0.0.1:19520",
                    "simnet",
                    hash,
                ],
                { encoding: "utf8", timeout: 15_000 },
            );
            assert.match(output, /Connected to/);
            assert.match(output, /bye!/);
            return output;
        };

        const first = await submitFixtureBlock();
        const unmerged = await rpc.getBlockRewardInfo({ hash: first.hash });
        assert.equal(unmerged.blockColor, "unknown");
        assert.equal(unmerged.rewardAmount, undefined);
        assert.match(runRewardExample(first.hash), /blockColor: 'unknown'/);

        const second = await submitFixtureBlock();
        const expectedReward = second.block.transactions?.[0]?.outputs[0]?.value;
        assert.ok(expectedReward !== undefined && expectedReward > 0n);
        const merged = await rpc.getBlockRewardInfo({ hash: first.hash });
        assert.equal(merged.blockColor, "blue");
        assert.equal(merged.mergingChainBlockHash, second.hash);
        assert.equal(merged.rewardAmount, expectedReward);
        const mergedOutput = runRewardExample(first.hash);
        assert.match(mergedOutput, /blockColor: 'blue'/);
        assert.ok(mergedOutput.includes(`rewardAmount: ${expectedReward}n`));

        // Query the same immutable block through the JSON transport, then
        // reconnect the same client and verify that no reward context is lost.
        const jsonRpc = new RpcClient({
            url: "ws://127.0.0.1:19521",
            encoding: Encoding.SerdeJson,
            networkId: "simnet",
        });
        for (let connection = 0; connection < 2; connection++) {
            await jsonRpc.connect();
            try {
                const jsonReward = await jsonRpc.getBlockRewardInfo({ hash: first.hash });
                assert.equal(jsonReward.header.hash, first.hash);
                assert.equal(jsonReward.blockColor, merged.blockColor);
                assert.equal(jsonReward.mergingChainBlockHash, merged.mergingChainBlockHash);
                assert.equal(jsonReward.confirmationCount, merged.confirmationCount);
                assert.equal(jsonReward.rewardAmount, merged.rewardAmount);
                const jsonUnmerged = await jsonRpc.getBlockRewardInfo({ hash: second.hash });
                assert.equal(jsonUnmerged.blockColor, "unknown");
                assert.equal(jsonUnmerged.rewardAmount, undefined);
                assert.deepEqual((await jsonRpc.getMempoolEntries(flags)).mempoolEntries, []);
                assert.deepEqual((await jsonRpc.getMempoolEntriesByAddresses({ addresses: [], ...flags })).entries, []);
                const { block } = await jsonRpc.getBlockTemplate({ payAddress });
                await assertCoinbaseRejected(jsonRpc, new Transaction(block.transactions[0]));
            } finally {
                await jsonRpc.disconnect();
            }
        }

        console.log("SDK Borsh/JSON mempool and reward contracts passed on local simnet");
    } finally {
        await rpc.disconnect();
    }
}

main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
