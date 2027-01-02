"use client";
import dynamic from "next/dynamic";
import { useEffect, useRef } from "react";
import { useDag } from "../application/use-dag";
import type { DagSource } from "../domain/snapshot";
import { LiveDagPreview } from "../../../../shared/live-ui/interface/live-dag-view";
import { LiveDagFull } from "../../../../shared/live-ui/interface/live-dag-full";
import { landingTransactionRows } from "../domain/landing-transaction-rows";
import { LatestTransactions } from "../../../../shared/live-ui/interface/latest-transactions";
import { fetchDagSnapshot } from "../infrastructure/http-source";
import { createSocketHints } from "../../../../shared/live-ui/kgi/src/socket-hints";
const liveHints = createSocketHints(process.env.NEXT_PUBLIC_DAG_SOCKET_URL);
import { ThemeToggle } from "../../site-chrome/interface/components/theme-toggle";
import "./live-dag.css";

const KgiGraph = dynamic(() => import("./kgi-graph").then(module => module.KgiGraph), {
  ssr:false, loading:()=><div className="qaspa-dag__empty">Loading BlockDAG…</div>,
});
function explorerTransactionLink(id:string) {
  const origin=process.env.NEXT_PUBLIC_EXPLORER_URL;
  if(origin) {
    try {
      const url=new URL(origin);
      if(url.protocol==="https:"&&!url.username&&!url.password) return <a href={new URL("/transactions/"+id,url).href} target="_blank" rel="noopener noreferrer"><code>{id.slice(0,12)}…</code></a>;
    } catch { /* no configured Explorer origin */ }
  }
  return <code>{id.slice(0,12)}…</code>;
}
export function LiveDagPanel({source=fetchDagSnapshot}:{source?:DagSource}={}) {
  const viewport=useRef<HTMLElement>(null);
  const state=useDag(source,source===fetchDagSnapshot?liveHints:undefined,viewport);
  const dagUrl=explorerDagUrl();
  const openBlock=dagUrl ? (hash:string) => {
    if (/^[0-9a-f]{64}$/i.test(hash)) window.open(new URL(`/blocks/${hash}`,dagUrl).href,"_blank","noopener,noreferrer");
  } : undefined;
  return <section ref={viewport} className="rr-home-section qaspa-dag" id="live-blockdag" aria-labelledby="qaspa-dag-title">
    <LiveDagPreview heading={<><h2 id="qaspa-dag-title">Live BlockDAG</h2>{state.status === "live" && state.snapshot?.network === "qaspa-testnet-2" && <span className="qaspa-dag__running"><strong>Testnet</strong><time dateTime="2026-12-29">launched 29 December 2026</time></span>}</>} state={state} Graph={KgiGraph} href={dagUrl ?? "/dag/"} onBlockClick={openBlock} actionBelow/>
    <LatestTransactions rows={landingTransactionRows(state.transactions, state.snapshot?.transactions)} renderLink={explorerTransactionLink} status={state.status==="live"?"Live observations · indexed when confirmed":state.snapshot?"Last observed · updating":"Connecting"}/>
  </section>;
}
function LocalDagPage({source}:{source:DagSource}) {
  const state=useDag(source,source===fetchDagSnapshot?liveHints:undefined);
  return <div className="rr-landing"><LiveDagFull state={state} Graph={KgiGraph} themeControl={<ThemeToggle/>}/></div>;
}
function RedirectDagPage({href}:{href:string}) {
  useEffect(()=>{window.location.replace(href);},[href]);
  return <main><a href={href}>Open live BlockDAG in Explorer</a></main>;
}
function explorerDagUrl():string|undefined {
  try {
    const raw=process.env.NEXT_PUBLIC_EXPLORER_URL;
    if (!raw) return undefined;
    const url=new URL(raw);
    return url.protocol==="https:" && !url.username && !url.password ? new URL("/dag/",url).href : undefined;
  } catch { return undefined; }
}
export function LiveDagPage({source=fetchDagSnapshot}:{source?:DagSource}={}) {
  const href=explorerDagUrl();
  return href ? <RedirectDagPage href={href}/> : <LocalDagPage source={source}/>;
}
