export const network = "pq-testnet-2";

function guide(slug: string, text: string, description: string) {
  const source = `docs/guides/${slug}.md`;
  const link = `/${network}/${slug}`;
  return { source, link, text, description, generated: `reference/generated/${source}` };
}

export const nodeGuide = guide("run-a-node", "Run a node",
  `Run a Qaspa ${network} node with Docker on Linux, connect to peers and check the network and sync status.`);
export const walletGuide = guide("create-a-wallet", "Create a wallet",
  `Create and back up a Qaspa ${network} wallet, get a mining address, send test coins and restore your keys.`);
export const miningGuide = guide("mine", "Mine",
  `Start solo CPU mining on Qaspa ${network}, check submitted blocks and see when test rewards become spendable.`);

export const guides = [nodeGuide, walletGuide, miningGuide];
