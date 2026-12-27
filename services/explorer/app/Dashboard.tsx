import KasLink from "./KasLink";
import { Amount } from "./components/Amount";
import { ExplorerGraphPreview, ExplorerLatestTransactions, useExplorerDag } from "./components/ExplorerLive";
import { useBlocks } from "./hooks/useBlocks";
import { useHashrate } from "./hooks/useHashrate";
import { useIncomingBlocks } from "./hooks/useIncomingBlocks";
import { useIndexState } from "./hooks/useIndexState";
import Card from "./layout/Card";
import { BLOCK_RATE_TITLE, blockRateText } from "./utils/blockRate";
import { balanceLabel } from "./utils/indexState";
import { useRetainedSupply } from "./hooks/useRetainedSupply";
import { knownProfile } from "./utils/qaspa";
import { reconcileMiningPayout, type RetainedPayout } from "./utils/miningPayout";
import { selectLatestBlocks } from "./utils/latestBlocks";
import numeral from "numeral";
import { useEffect, useRef, useState } from "react";


const Unavailable = ({ why }: { why: string }) => (
  <span className="text-gray-500 dark:text-gray-400" title={why}>
    Unavailable
  </span>
);
const Loading = () => <span className="text-gray-500 dark:text-gray-400">Loading…</span>;
/** Until the first answer a value is loading, not unavailable. */
const Missing = ({ loading, why }: { loading: boolean; why: string }) => (loading ? <Loading /> : <Unavailable why={why} />);
const count = (n: number | undefined, loading: boolean, why: string) =>
  n === undefined ? <Missing loading={loading} why={why} /> : numeral(n).format("0,0");
const FEED_CONNECT_MS = 5_000;

/** Every number here comes from the API or the node (via /ready); what is not reported is shown as unavailable. */
const Dashboard = () => {
  const { state, ready, current } = useIndexState();
  const { data: blocks, isPending: blocksLoading } = useBlocks(8);
  const { data: hashrate, isPending: hashrateLoading } = useHashrate();
  const { blockRate } = useIncomingBlocks();
  const loading = state === "loading";
  const [feedConnecting, setFeedConnecting] = useState(true);
  useEffect(() => {
    const timer = setTimeout(() => setFeedConnecting(false), FEED_CONNECT_MS);
    return () => clearTimeout(timer);
  }, []);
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
  const dag = useExplorerDag(identity && profile ? coverage?.history_start_hash : undefined, loading);
  const payoutRows = dag.snapshot?.transactions;
  const [lastPayout, setLastPayout] = useState<RetainedPayout | null>(null);
  useEffect(() => {
    setLastPayout(previous => reconcileMiningPayout(identity, previous, payoutRows));
  }, [identity, payoutRows]);
  const payout = reconcileMiningPayout(identity, lastPayout, payoutRows)?.sompi;
  const graphBlocks = selectLatestBlocks(dag.graph?.blocks, dag.snapshot?.blocks, blocks);
  const liveRows = graphBlocks.slice(0, 8);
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
      <h1 className="sr-only">Qaspa Explorer</h1>
      <div className="grid w-full grid-cols-1 gap-2 p-4 sm:grid-cols-2 sm:p-8 lg:grid-cols-4">
        <Card
          title="Node DAA score"
          value={count(coverage?.node_virtual_daa_score, loading, "The API has no verified node connection.")}
          subtext="virtual, reported by the node"
        />
        <Card
          title="Indexed DAA score"
          value={count(coverage?.cursor_daa_score, loading, "The index has no stored cursor.")}
          subtext="selected-chain cursor of the index"
        />
        <Card
          title="Blue score"
          value={count(blocks?.[0]?.blueScore, blocksLoading, "No indexed blocks.")}
          subtext="newest indexed block"
        />
        <Card
          title={BLOCK_RATE_TITLE}
          value={
            blockRate.kind === "unavailable" ? (
              <Missing loading={feedConnecting} why="The live block feed is not connected." />
            ) : (
              blockRateText(blockRate)
            )
          }
          subtext="received by this page from the live feed"
        />
        <Card
          title="Hashrate"
          value={
            hashrate?.available ? hashrate.hashrate_formatted : <Missing loading={hashrateLoading} why="The API has no node estimate." />
          }
          subtext="node estimate"
        />
        <Card
          title="Coinbase maturity"
          value={profile ? `${profile.coinbaseMaturityDaa} DAA` : <Missing loading={loading} why="Unknown network profile." />}
          subtext={profile ? `${profile.profile} consensus parameter` : loading ? "consensus parameter" : "unknown profile"}
        />
        <Card
          title="Latest mining payout"
          value={payout != null ? <Amount sompi={BigInt(payout)} /> : <Missing loading={dag.status === "loading"} why="No accepted indexed mining payout observed yet." />}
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
              <Missing loading={loading || supply.loading} why="Shown only after the index verifies current funds." />
            )
          }
          subtext="sum of indexed unspent outputs"
        />
      </div>

      <ExplorerGraphPreview state={dag}/>
      <div className="grid w-full grid-cols-1 gap-2 xl:grid-cols-2">
        <div className="qaspa-explorer-live min-w-0">
          <section className="qaspa-live-txs qaspa-live-blocks" aria-label="Latest blocks">
            <div className="qaspa-live-txs__header"><h2>Latest blocks</h2></div>
            <div className="qaspa-live-txs__scroll"><table>
              <thead><tr><th scope="col">Block</th><th scope="col">Blue score</th><th scope="col">Txs</th><th scope="col">Time (UTC)</th></tr></thead>
              <tbody>{liveRows.map(block => {
                const indexed = indexedByHash.get(block.hash);
                return <tr key={block.hash} data-block-id={block.hash} className={newBlocks.has(block.hash) ? "qaspa-live-txs__new" : undefined}>
                  <td title={block.hash}><KasLink linkType="block" link shorten mono to={block.hash}/></td>
                  <td>{indexed ? numeral(indexed.blueScore).format("0,0") : block.blueScore !== undefined ? block.blueScore.replace(/\B(?=(\d{3})+(?!\d))/g, ",") : "—"}</td>
                  <td>{indexed?.txCount ?? block.txCount ?? "—"}</td>
                  <td><time dateTime={new Date(Number(block.timestampMs)).toISOString()}>{new Date(Number(block.timestampMs)).toISOString().slice(11,19)}</time></td>
                </tr>;
              })}</tbody>
            </table></div>
          </section>
        </div>
        <ExplorerLatestTransactions state={dag} identity={identity}/>
      </div>
    </>
  );
};

export default Dashboard;
