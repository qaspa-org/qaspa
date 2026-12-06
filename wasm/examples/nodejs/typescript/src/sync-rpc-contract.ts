// Compile against the actual Node SDK declarations and run against a fresh local simnet.
import assert = require("node:assert/strict");
import { execFileSync } from "node:child_process";

globalThis.WebSocket = require("websocket").w3cwebsocket;
const { RpcClient, Encoding }: typeof import("../../../../nodejs/kaspa") =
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

        // The current sink is not yet merged by a later chain block.
        const { sink } = await rpc.getBlockDagInfo();
        const reward = await rpc.getBlockRewardInfo({ hash: sink });
        assert.equal(reward.blockColor, "unknown");
        assert.equal(reward.rewardAmount, undefined);
        // Smoke the shipped JavaScript example against this same local node,
        // using its own canonical sink hash, not a public Kaspa resolver.
        const exampleOutput = execFileSync(
            process.execPath,
            [
                require.resolve("../../javascript/general/get-block-reward.js"),
                "ws://127.0.0.1:19520",
                "simnet",
                sink,
            ],
            { encoding: "utf8", timeout: 15_000 },
        );
        assert.match(exampleOutput, /Connected to/);
        assert.match(exampleOutput, /unknown/);
        assert.match(exampleOutput, /bye!/);

        console.log("SDK mempool and reward contracts passed on local simnet");
    } finally {
        await rpc.disconnect();
    }
}

main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
