export const origin = "https://docs.qaspa.tech";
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
export const miningGuide = guide("mine", "Solo CPU mining",
  `Start solo CPU mining on Qaspa ${network}, check submitted blocks and see when test rewards become spendable.`);

export const guides = [nodeGuide, walletGuide, miningGuide];

function reference(source: string, text: string, description: string) {
  return {
    source, text, description,
    link: `/reference/generated/${source.toLowerCase().replace(/\.md$/, "")}`
  };
}

const operators = [
  reference("operator/RUNBOOK.md", "Cockpit walkthrough",
    "Install, diagnose, update and recover a controlled Qaspa development node on Ubuntu with Cockpit."),
  reference("operator/README.md", "Node and bridge roles",
    "Check Qaspa operator artifacts, installation steps, settings and updates for the node and optional bridge roles."),
  reference("bridge/docs/README.md", "Stratum bridge",
    "Follow the controlled Qaspa DevNet solo mining procedure and inspect the Stratum bridge interface."),
  reference("services/release-bundle/RUNBOOK.md", "Service operations",
    "Install, back up and recover the Qaspa DevNet services bundle, including PostgreSQL, the indexer and the API.")
];

const development = [
  reference("docs/DEVELOPMENT.md", "Build and test",
    "Set up a Qaspa development checkout, configure Git hooks, build the software and run local checks."),
  reference("docs/protocol/PQ_PAYMENT_V1.md", "PQ payment v1",
    "Read the candidate Qaspa post-quantum payment format, signing rules, resource costs and qualification limits."),
  reference("docs/explorer/05_go_rest_api_endpoints_contract.md", "Explorer REST API",
    "Look up Qaspa Explorer API routes and responses. The example deployment URLs in this contract do not establish a live public endpoint.")
];

const planning = [
  reference("docs/product/STATUS.md", "Engineering status",
    "Review dated Qaspa engineering milestones, test profiles, integration findings and outstanding work."),
  reference("docs/product/QASPA_MVP.md", "Product scope",
    "Check the scope and order of Qaspa payments, wallet recovery, mining, services and optional receiving privacy."),
  reference("docs/product/LAUNCH_READINESS_CHECKLIST.md", "Launch checklist",
    "Review the evidence Qaspa requires for public testing and Mainnet, from network identity to recovery.")
];

export const references = [...operators, ...development, ...planning];

const start = [
  { text: "What is Qaspa?", link: "/guide/overview" },
  { text: "Network and launch", link: "/guide/network" },
  { text: "Post-quantum payments", link: "/guide/post-quantum-payments" },
  { text: "Proof of work and blockDAG", link: "/guide/proof-of-work-blockdag" },
  { text: "Glossary", link: "/guide/glossary" }
];

const nodes = [
  nodeGuide,
  { text: "Operate and troubleshoot", link: "/guide/node-operations" }
];

const mining = [
  miningGuide,
  { text: "Track mining rewards", link: "/guide/mining-rewards" }
];

const linkOnly = ({ text, link }: { text: string, link: string }) => ({ text, link });
const sections = [
  { text: "Start here", items: start },
  { text: "Node operators", items: nodes.map(linkOnly) },
  { text: "Wallet", items: [linkOnly(walletGuide)] },
  { text: "Solo miners", items: mining.map(linkOnly) }
];

const referenceGroups = [
  { text: "Developers", items: [
    { text: "Source and architecture", link: "/guide/development" },
    ...development.map(linkOnly)
  ] },
  { text: "DevNet operations", items: operators.map(linkOnly) },
  { text: "Project", items: [
    { text: "Roadmap", link: "/guide/roadmap" },
    ...planning.map(linkOnly)
  ] }
];

export const sidebar = [
  ...sections,
  ...referenceGroups.map(group => ({ ...group, collapsed: true }))
];

export const nav = [
  { text: "Start here", link: start[0].link, activeMatch: "^/guide/(overview|network|glossary|post-quantum-payments|proof-of-work-blockdag)$" },
  { text: "Nodes", link: nodeGuide.link, activeMatch: "/(run-a-node|node-operations)$" },
  { text: "Wallet", link: walletGuide.link },
  { text: "Mining", link: miningGuide.link, activeMatch: "/(mine|mining-rewards)$" },
  { text: "Reference", items: referenceGroups }
];
