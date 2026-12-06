// @ts-ignore
globalThis.WebSocket = require("websocket").w3cwebsocket; // W3C WebSocket module shim

const kaspa = require("../../../../nodejs/kaspa");
const { RpcClient, Encoding } = kaspa;

kaspa.initConsolePanicHook();

// Use a Qaspa node and a block from that node, never a public Kaspa resolver.
const [url, networkId, BLOCK_HASH] = process.argv.slice(2);
if (!url || !networkId || !BLOCK_HASH || !/^[a-fA-F0-9]{64}$/.test(BLOCK_HASH)) {
  console.error("Usage: node get-block-reward.js <qaspa-wrpc-url> <network-id> <block-hash>");
  process.exit(1);
}

(async () => {
  const rpc = new RpcClient({
    url,
    encoding: Encoding.Borsh,
    networkId,
  });

  console.log("Connecting to Qaspa RPC endpoint...");
  await rpc.connect();
  console.log(`Connected to ${rpc.url}`);

  try {
    console.log("Querying block reward for block:", BLOCK_HASH);

    const rewardInfo = await rpc.getBlockRewardInfo({
      hash: BLOCK_HASH,
    });

    console.log({ rewardInfo });
  } finally {
    await rpc.disconnect();
    console.log("bye!");
  }
})().catch((err) => {
  console.error("GetBlockRewardInfo example failed:", err);
  process.exitCode = 1;
});
