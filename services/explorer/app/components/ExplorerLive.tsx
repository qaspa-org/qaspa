import { lazy, Suspense, useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { api } from "../api/http";
import type { TransactionData } from "../hooks/useTransactionById";
import { parseSompi } from "../utils/sompi";
import type { ActivityTransaction } from "../../shared/live-ui/domain/snapshot";
import { useDag, type DagState, type SubscribeDagHints } from "../../shared/live-ui/application/use-dag";
import { createDagSource } from "../../shared/live-ui/infrastructure/http-source";
import { LiveDagPreview } from "../../shared/live-ui/interface/live-dag-view";
import { LiveDagFull } from "../../shared/live-ui/interface/live-dag-full";
import { LatestTransactions } from "../../shared/live-ui/interface/latest-transactions";
import type { KgiGraphProps } from "../../shared/live-ui/interface/kgi-graph";
import { config } from "../config";
import { landingDagUrl } from "../api/landing-dag-url";
import { socket } from "../api/socket";
import { acquireSocketRoom } from "../hooks/useSocketRoom";
import KasLink from "../KasLink";
import ThemeToggle from "./ThemeToggle";
import { useIndexState } from "../hooks/useIndexState";
import { knownProfile, txKind } from "../utils/qaspa";
import "../../shared/live-ui/interface/live-dag.css";
import "./explorer-live.css";

const LazyGraph = lazy(() => import("../../shared/live-ui/interface/kgi-graph").then(m => ({ default: m.KgiGraph })));
function Graph(props: KgiGraphProps) {
  return <Suspense fallback={<div className="qaspa-dag__empty">Loading BlockDAG…</div>}><LazyGraph {...props}/></Suspense>;
}

const subscribe:SubscribeDagHints = wake=>{
  const added=(event:unknown)=>wake(event);
  const reset=()=>wake();
  socket.on("new-block",added);
  socket.on("connect",reset);socket.on("disconnect",reset);socket.on("dag-reset",reset);
  const release=acquireSocketRoom("blocks");
  return()=>{socket.off("new-block",added);socket.off("connect",reset);socket.off("disconnect",reset);socket.off("dag-reset",reset);release();};
};

/** `pending`: the network is not known yet, so the graph is loading and not unavailable. */
export function useExplorerDag(genesis: string | undefined, pending = false): DagState {
  const source = useMemo(() => {
    const load = createDagSource(landingDagUrl(config.api.baseUrl));
    return async (signal: AbortSignal) => {
      if (!genesis) throw new Error("Unverified development network");
      const snapshot = await load(signal);
      if (snapshot.genesis !== genesis) throw new Error("Unexpected genesis");
      return snapshot;
    };
  }, [genesis]);
  const state = useDag(source,genesis?subscribe:undefined);
  if (!genesis) return { snapshot: null, status: pending ? "loading" : "unavailable" };
  if (state.snapshot && state.snapshot.genesis !== genesis) return { snapshot: null, status: "loading" };
  return state;
}

export function ExplorerGraphPreview({state}:{state:DagState}) {
  return <section className="qaspa-explorer-live w-full" id="explorer-live-dag" aria-label="Live BlockDAG">
    <LiveDagPreview heading={<h2 className="text-xl">Live BlockDAG</h2>} state={state} Graph={Graph} href="/dag/" showMetrics={false}/>
  </section>;
}

export function ExplorerLatestTransactions({state,identity}:{state:DagState;identity:string|undefined}) {
  const rows = state.transactions ?? state.snapshot?.transactions;
  // The graph requires a live, verified node; the indexed history does not.
  // Keep the shared view and the existing DB-backed endpoints. Only fetch
  // this fallback when the graph has not supplied any transaction window.
  const indexed = useQuery({
    queryKey: ["transactions", "latest-indexed", identity],
    enabled: !!identity && rows === undefined,
    refetchInterval: 5000,
    queryFn: async ({signal}): Promise<ActivityTransaction[]> => {
      const {data: blocks} = await api.get<{hash:string}[]>("/blocks?limit=4", {signal});
      const ids = await Promise.all(blocks.map(async ({hash}) => {
        const {data} = await api.get<{verboseData:{transactionIds:string[]}}>(`/blocks/${hash}`, {signal});
        return data.verboseData.transactionIds;
      }));
      const transactionIds = [...new Set(ids.flat())].slice(0,8);
      if (!transactionIds.length) return [];
      const {data} = await api.post<TransactionData[]>("/transactions/search", {transactionIds}, {
        params:{resolve_previous_outpoints:"light"}, signal
      });
      return data.map(t => ({
        id:t.transaction_id, kind:txKind(t), accepted:t.is_accepted,
        outputTotalSompi:t.outputs === null ? null : t.outputs.reduce((sum,o)=>sum+parseSompi(o.amount),0n).toString(),
        timestampMs:String(t.block_time)
      }));
    }
  });
  const fallback = identity ? indexed.data : undefined;
  return <div className="qaspa-explorer-live min-w-0">
    <LatestTransactions rows={rows ?? fallback}
      status={rows !== undefined
        ? state.status==="live"?"Live observations · indexed when confirmed":"Last observed · updating"
        : fallback !== undefined?"Indexed history · graph unavailable":indexed.isFetching?"Loading indexed history":state.status==="loading"?"Connecting":"Unavailable"}
      renderLink={id=><KasLink linkType="transaction" link shorten mono to={id}/>}/>
  </div>;
}

export function ExplorerFullDag() {
  const { ready, state: index } = useIndexState();
  const genesis = ready?.checks.chain === "ok" && knownProfile(ready.coverage) ? ready.coverage.history_start_hash : undefined;
  const state = useExplorerDag(genesis, index === "loading");
  return <div className="qaspa-explorer-live w-full"><LiveDagFull state={state} Graph={Graph} themeControl={<ThemeToggle/>} blockHref={hash=>`/blocks/${encodeURIComponent(hash)}`}/></div>;
}
