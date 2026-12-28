export type GlobeSite = {
  id: string;
  latitude: number;
  longitude: number;
  kind: "node" | "miner";
  count: number;
};

export type GlobeEvent = {
  kind: "block" | "transaction";
  from: string;
  to: string;
};

export type GlobeFeed = {
  label: string;
  subscribe: (receive: (sites: readonly GlobeSite[], totals: { nodes: number; miners: number }) => void,
    event: (event: GlobeEvent) => void) => () => void;
};

const sites: readonly GlobeSite[] = [
  { id: "fra", latitude: 50, longitude: 9, kind: "node", count: 5 },
  { id: "nyc", latitude: 41, longitude: -74, kind: "node", count: 4 },
  { id: "sin", latitude: 1, longitude: 104, kind: "node", count: 4 },
  { id: "gru", latitude: -23, longitude: -46, kind: "node", count: 2 },
  { id: "jnb", latitude: -26, longitude: 28, kind: "node", count: 3 },
  { id: "hel", latitude: 60, longitude: 25, kind: "miner", count: 12 },
  { id: "lhr", latitude: 51, longitude: -1, kind: "miner", count: 7 },
  { id: "yvr", latitude: 49, longitude: -123, kind: "miner", count: 5 },
  { id: "tyo", latitude: 36, longitude: 139, kind: "miner", count: 10 },
  { id: "syd", latitude: -34, longitude: 151, kind: "miner", count: 7 },
];

export const demoGlobeFeed: GlobeFeed = {
  label: "Network demo",
  subscribe(receive, event) {
    const nodes = sites.filter((site) => site.kind === "node");
    const miners = sites.filter((site) => site.kind === "miner");
    receive(sites, {
      nodes: nodes.reduce((total, site) => total + site.count, 0),
      miners: miners.reduce((total, site) => total + site.count, 0),
    });
    const routes: readonly GlobeEvent[] = [
      { kind: "block", from: "hel", to: "fra" },
      { kind: "transaction", from: "fra", to: "nyc" },
      { kind: "transaction", from: "jnb", to: "fra" },
      { kind: "block", from: "tyo", to: "sin" },
      { kind: "transaction", from: "sin", to: "jnb" },
      { kind: "block", from: "lhr", to: "fra" },
      { kind: "transaction", from: "nyc", to: "gru" },
      { kind: "block", from: "yvr", to: "nyc" },
      { kind: "block", from: "syd", to: "sin" },
      { kind: "transaction", from: "gru", to: "jnb" },
      { kind: "transaction", from: "nyc", to: "fra" },
      { kind: "transaction", from: "jnb", to: "sin" },
    ];
    let index = 0;
    const timer = window.setInterval(() => {
      if (!document.hidden) event(routes[index++ % routes.length]);
    }, 265);
    return () => window.clearInterval(timer);
  },
};
