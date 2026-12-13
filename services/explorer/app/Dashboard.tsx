import KasLink from "./KasLink";
import PageTable from "./PageTable";
import { Amount } from "./components/Amount";
import { IndexTag } from "./components/Tag";
import { ExplorerGraphPreview, ExplorerLatestTransactions, useExplorerDag } from "./components/ExplorerLive";
import SearchBox from "./header/SearchBox";
import { useBlocks } from "./hooks/useBlocks";
import { useHashrate } from "./hooks/useHashrate";
import { useIncomingBlocks } from "./hooks/useIncomingBlocks";
import { useIndexState } from "./hooks/useIndexState";
import Card from "./layout/Card";
import { balanceLabel } from "./utils/indexState";
import { useRetainedSupply } from "./hooks/useRetainedSupply";
import { knownProfile, networkKind } from "./utils/qaspa";
import dayjs from "dayjs";
import relativeTime from "dayjs/plugin/relativeTime";
import numeral from "numeral";
import { useEffect, useRef, useState } from "react";

dayjs.extend(relativeTime);

const Unavailable = ({ why }: { why: string }) => (
  <span className="text-gray-500 dark:text-gray-400" title={why}>
    Unavailable
  </span>
);
const count = (n: number | undefined, why: string) =>
  n === undefined ? <Unavailable why={why} /> : numeral(n).format("0,0");

/** Every number here comes from the API or the node (via /ready); what is not reported is shown as unavailable. */
const Dashboard = () => {
  const [search, setSearch] = useState("");
  const { state, ready, current } = useIndexState();
  const { data: blocks } = useBlocks(6);
  const { data: hashrate } = useHashrate();
  const { blocksPerSecond } = useIncomingBlocks();
  const coverage = ready?.coverage;
  const name = coverage?.network_name;
  const profile = knownProfile(coverage);
  // Scope retained data to a verified chain identity; never carry it across a network switch.
  const identity = coverage?.history_from_genesis && coverage.history_start_hash && name && ready?.checks.chain === "ok"
    ? `${name}:${coverage.history_start_hash}`
    : undefined;
  const fundsClaim = !!identity && state === "ready" && balanceLabel(state, ready, 1n, true) === null;
  const allowRetained = fundsClaim || (!!identity && (state === "stale" || state === "node_unavailable" || state === "unavailable"));
  const supply = useRetainedSupply(identity, fundsClaim, allowRetained, current);
  const dag = useExplorerDag(identity && profile ? coverage?.history_start_hash : undefined);
  const latestPayout = dag.snapshot?.transactions?.find(tx => tx.kind === "mining_reward" && tx.accepted && tx.outputTotalSompi !== null);
  const [lastPayout, setLastPayout] = useState<{ genesis: string; sompi: string } | null>(null);
  useEffect(() => {
    if (!identity || !coverage?.history_start_hash) { setLastPayout(null); return; }
    if (latestPayout?.outputTotalSompi != null) setLastPayout({ genesis: coverage.history_start_hash, sompi: latestPayout.outputTotalSompi });
  }, [identity, coverage?.history_start_hash, latestPayout?.id, latestPayout?.outputTotalSompi]);
  const payout = latestPayout?.outputTotalSompi ?? (lastPayout?.genesis === coverage?.history_start_hash ? lastPayout?.sompi : undefined);
  const graphBlocks = dag.graph?.blocks ?? dag.snapshot?.blocks ?? [];
  const liveRows = graphBlocks.slice(0, 6);
  const indexedByHash = new Map((blocks ?? []).map(block => [block.hash, block]));
  const [newBlocks, setNewBlocks] = useState<Set<string>>(new Set());
  const previousBlocks = useRef<Set<string> | null>(null);
  const blockTimers = useRef(new Map<string, ReturnType<typeof setTimeout>>());
  const blockIds = liveRows.map(block => block.hash).join(",");
  useEffect(() => {
    if (!blockIds) return;
    const ids = new Set(blockIds.split(","));
    const added = previousBlocks.current ? [...ids].filter(id => !previousBlocks.current!.has(id)) : [];
    previousBlocks.current = ids;
    if (!added.length) return;
    setNewBlocks(old => new Set([...old, ...added]));
    for (const id of added) {
      clearTimeout(blockTimers.current.get(id));
      blockTimers.current.set(id, setTimeout(() => {
        blockTimers.current.delete(id);
        setNewBlocks(old => { const next = new Set(old); next.delete(id); return next; });
      }, 1000));
    }
  }, [blockIds]);
  useEffect(() => { const timers = blockTimers.current; return () => { for (const timer of timers.values()) clearTimeout(timer); timers.clear(); }; }, []);

  return (
    <>
      <div className="flex w-full flex-col gap-y-4 rounded-4xl bg-white px-4 py-8 sm:px-8 md:px-14 md:py-12 dark:bg-slate-800">
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="text-3xl lg:text-[44px] dark:text-gray-100">Qaspa Explorer</h1>
          <IndexTag state={state} />
        </div>
        <span className="text-lg text-gray-600 dark:text-gray-300" data-testid="network-identity">
          {name
            ? `Qaspa ${networkKind(name)} · ${profile?.profile ?? `node network ${name}`}`
            : "Network not reported yet"}
        </span>
        <SearchBox value={search} onChange={setSearch} className="w-full py-3" />
      </div>

      <div className="grid w-full grid-cols-1 gap-2 p-4 sm:grid-cols-2 sm:p-8 lg:grid-cols-4">
        <Card
          title="Node DAA score"
          value={count(coverage?.node_virtual_daa_score, "The API has no verified node connection.")}
          subtext="virtual, reported by the node"
        />
        <Card
          title="Indexed DAA score"
          value={count(coverage?.cursor_daa_score, "The index has no stored cursor.")}
          subtext="selected-chain cursor of the index"
        />
        <Card
          title="Blue score"
          value={count(blocks?.[0]?.blueScore, "No indexed blocks.")}
          subtext="newest indexed block"
        />
        <Card
          title="Blocks per second"
          value={
            blocksPerSecond > 0 ? (
              numeral(blocksPerSecond).format("0.00")
            ) : (
              <Unavailable why="No new block observed since this page opened." />
            )
          }
          subtext="observed while this page is open"
        />
        <Card
          title="Hashrate"
          value={
            hashrate?.available ? hashrate.hashrate_formatted : <Unavailable why="The API has no node estimate." />
          }
          subtext="node estimate"
        />
        <Card
          title="Coinbase maturity"
          value={profile ? `${profile.coinbaseMaturityDaa} DAA` : <Unavailable why="Unknown network profile." />}
          subtext={profile ? `${profile.profile} consensus parameter` : "unknown profile"}
        />
        <Card
          title="Latest mining payout"
          value={payout != null ? <Amount sompi={BigInt(payout)} /> : <Unavailable why="No accepted indexed mining payout observed yet." />}
          subtext="last accepted coinbase payout; may include merged rewards and fees"
        />
        <Card
          title="Indexed supply"
          value={
            supply.value !== undefined ? (
              <>
                <Amount sompi={supply.value} testId="indexed-supply" />
                <span data-testid="indexed-supply-state" data-state={supply.current ? "current" : "retained"} className="block text-xs text-gray-500 dark:text-gray-400">
                  {supply.current ? "Verified at current checkpoint" : "Last verified · updating"}
                </span>
              </>
            ) : (
              <Unavailable why="Shown only after the index verifies current funds." />
            )
          }
          subtext="sum of indexed unspent outputs"
        />
      </div>

      <ExplorerGraphPreview state={dag}/>
      <div className="grid w-full grid-cols-1 gap-2 xl:grid-cols-2">
        <div className="p-4 sm:p-8">
          <h2 className="mb-2 text-xl">Latest blocks</h2>
          <PageTable
            className="w-full"
            headers={["Block", "Blue score", "Txs", "Time"]}
            rowKeys={liveRows.map(block => block.hash)}
            rowClassNames={liveRows.map(block => newBlocks.has(block.hash) ? "qaspa-block-new" : "")}
            rows={liveRows.map((block) => {
              const indexed = indexedByHash.get(block.hash);
              return [
                <KasLink linkType="block" link shorten mono to={block.hash} />,
                indexed ? numeral(indexed.blueScore).format("0,0") : "—",
                indexed?.txCount ?? "—",
                dayjs(Number(block.timestampMs)).fromNow(),
              ];
            })}
          />
        </div>
        <ExplorerLatestTransactions state={dag}/>
      </div>
    </>
  );
};

export default Dashboard;
