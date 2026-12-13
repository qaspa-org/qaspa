import { lazy, Suspense, useMemo } from "react";
import { useDag, type DagState, type SubscribeDagHints } from "../../shared/live-ui/application/use-dag";
import { createDagSource } from "../../shared/live-ui/infrastructure/http-source";
import { LiveDagPreview } from "../../shared/live-ui/interface/live-dag-view";
import { LiveDagFull } from "../../shared/live-ui/interface/live-dag-full";
import { LatestTransactions } from "../../shared/live-ui/interface/latest-transactions";
import type { KgiGraphProps } from "../../shared/live-ui/interface/kgi-graph";
import { config } from "../config";
import { socket } from "../api/socket";
import { acquireSocketRoom } from "../hooks/useSocketRoom";
import KasLink from "../KasLink";
import ThemeToggle from "./ThemeToggle";
import { useIndexState } from "../hooks/useIndexState";
import { knownProfile } from "../utils/qaspa";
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

export function useExplorerDag(genesis: string | undefined): DagState {
  const source = useMemo(() => {
    const load = createDagSource(config.api.baseUrl.replace(/\/+$/, "") + "/api/landing-dag");
    return async (signal: AbortSignal) => {
      if (!genesis) throw new Error("Unverified development network");
      const snapshot = await load(signal);
      if (snapshot.genesis !== genesis) throw new Error("Unexpected genesis");
      return snapshot;
    };
  }, [genesis]);
  const state = useDag(source,genesis?subscribe:undefined);
  if (!genesis) return { snapshot: null, status: "unavailable" };
  if (state.snapshot && state.snapshot.genesis !== genesis) return { snapshot: null, status: "loading" };
  return state;
}

export function ExplorerGraphPreview({state}:{state:DagState}) {
  return <section className="qaspa-explorer-live w-full" id="explorer-live-dag" aria-label="Live BlockDAG">
    <LiveDagPreview heading={<h2 className="text-xl">Live BlockDAG</h2>} state={state} Graph={Graph} href="/dag/" showMetrics={false}/>
  </section>;
}

export function ExplorerLatestTransactions({state}:{state:DagState}) {
  return <div className="qaspa-explorer-live min-w-0">
    <LatestTransactions rows={state.transactions ?? state.snapshot?.transactions}
      status={state.status==="live"?"Live observations · indexed when confirmed":state.snapshot?"Last observed · updating":state.status==="loading"?"Connecting":"Unavailable"}
      renderLink={id=><KasLink linkType="transaction" link shorten mono to={id}/>}/>
  </div>;
}

export function ExplorerFullDag() {
  const { ready } = useIndexState();
  const genesis = ready?.checks.chain === "ok" && knownProfile(ready.coverage) ? ready.coverage.history_start_hash : undefined;
  const state = useExplorerDag(genesis);
  return <div className="qaspa-explorer-live w-full"><LiveDagFull state={state} Graph={Graph} themeControl={<ThemeToggle/>}/></div>;
}
