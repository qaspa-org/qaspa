// Read an isolated node through the same loopback namespace. No npm dependencies.
declare const process: { argv: string[], exit: (status: number) => never };
type Dag = { blockCount: number, network: string, sink: string };
type BlockResponse = { block: { header: { hash: string, utxoCommitment: string } } };
type Entry = {
    address: string,
    outpoint: { transactionId: string, index: number },
    utxoEntry: { amount: number, isCoinbase: boolean, blockDaaScore: number },
};
const [port, operation, payout, chain, genesis] = process.argv.slice(2);
if (!/^[1-9][0-9]{0,4}$/.test(port) || Number(port) > 65535) throw new Error("invalid loopback port");
const hex = /^[a-f0-9]{64}$/;
const timeout = setTimeout(() => process.exit(1), 5000);

async function snapshot() {
    const ws = new WebSocket("ws://127.0.0.1:" + port);
    await new Promise<void>((resolve, reject) => {
        ws.onopen = () => resolve();
        ws.onerror = () => reject(new Error("wRPC unavailable"));
    });
    let id = 0;
    const rpc = <T,>(method: string, params = {}): Promise<T> => new Promise((resolve, reject) => {
        ws.onmessage = (message) => {
            const result = JSON.parse(message.data);
            if (result.id !== id || !result.params || result.error) reject(new Error("invalid " + method));
            else resolve(result.params);
        };
        ws.send(JSON.stringify({ id: ++id, method, params }));
    });
    try {
        const info = await rpc<{networkId: string, pqChainId: string, genesisHash: string, pqPaymentVersion: number,
                                hasUtxoIndex: boolean}>("getServerInfo");
        if (info.networkId !== "testnet-3" || info.pqChainId !== chain || info.genesisHash !== genesis ||
            info.pqPaymentVersion !== 3 || !info.hasUtxoIndex) throw new Error("wrong live node profile");
        const dag = await rpc<Dag>("getBlockDagInfo");
        if (dag.network !== "testnet-3" || !Number.isSafeInteger(dag.blockCount) || !hex.test(dag.sink))
            throw new Error("unexpected DAG identity");
        if (operation === "count") {
            console.log(dag.blockCount);
        } else {
            const peers = await rpc<{peerInfo: unknown[]}>("getConnectedPeerInfo");
            if (peers.peerInfo.length !== (operation === "alone" ? 0 : 1)) throw new Error("wrong peer count");
            const { block } = await rpc<BlockResponse>("getBlock", { hash: dag.sink, includeTransactions: false });
            const { entries } = await rpc<{ entries: Entry[] }>("getUtxosByAddresses", { addresses: [payout] });
            if (block.header.hash !== dag.sink || !hex.test(block.header.utxoCommitment) || entries.length === 0)
                throw new Error("incomplete sink or reward index");
            const records = entries.map(({ address, outpoint, utxoEntry: e }) => {
                if (address !== payout || !e.isCoinbase || !hex.test(outpoint.transactionId) ||
                    !Number.isSafeInteger(outpoint.index) || !Number.isSafeInteger(e.amount) || e.amount <= 0 ||
                    !Number.isSafeInteger(e.blockDaaScore)) throw new Error("invalid indexed payout");
                return [outpoint.transactionId, outpoint.index, e.amount, e.blockDaaScore].join(":");
            }).sort();
            const after = await rpc<Dag>("getBlockDagInfo");
            if (after.sink !== dag.sink || after.blockCount !== dag.blockCount) throw new Error("moving tip");
            const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(JSON.stringify(records)));
            const index = Array.from(new Uint8Array(digest), x => x.toString(16).padStart(2, "0")).join("");
            console.log(dag.blockCount, dag.sink, block.header.utxoCommitment, entries.length, index);
        }
    } finally {
        ws.close();
    }
}

if (operation === "stats") {
    const result = await fetch("http://127.0.0.1:" + port + "/stats", { redirect: "error" });
    const { hashes_computed: hashes, blocks_found: blocks } = await result.json();
    if (!Number.isSafeInteger(hashes) || !Number.isSafeInteger(blocks)) throw new Error("invalid stats");
    console.log(hashes, blocks, Date.now());
} else {
    await snapshot();
}
clearTimeout(timeout);
