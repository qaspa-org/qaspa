"use client";
import { useCallback, useEffect, useState } from "react";
import dynamic from "next/dynamic";
import { useDag, type DagState } from "../application/use-dag";
import { formatUnsigned, formatIndexedSupply, formatHashrate, type DagSource, type DagBlock } from "../domain/snapshot";
import { fetchDagSnapshot } from "../infrastructure/http-source";
import { ThemeToggle } from "../../site-chrome/interface/components/theme-toggle";
import "./live-dag.css";

const KgiGraph = dynamic(() => import("./kgi-graph").then(module => module.KgiGraph), {
  ssr:false, loading:()=><div className="qaspa-dag__empty">Loading BlockDAG…</div>,
});
const labels = {loading:"Connecting",live:"Live",delayed:"Delayed",unavailable:"Unavailable"} as const;
const timeLabel = (time:string) => new Date(time).toISOString().slice(11,19)+" UTC";
function DagStatus({ snapshot,status }:DagState) {
  return <div className="qaspa-dag__status" data-status={status}>
    <span className="qaspa-dag__dot" aria-hidden="true"/><strong role="status">{labels[status]}</strong>
    <span>Qaspa DevNet · controlled development network</span>
    {snapshot && <time dateTime={snapshot.observedAt}>Updated {timeLabel(snapshot.observedAt)}</time>}
  </div>;
}
function LiveMetric({label,value,detail,testId}:{label:string;value:string;detail:string;testId:string}) {
  return <div className="qaspa-dag__metric"><dt>{label}</dt>
    <dd data-testid={testId}><span className="qaspa-dag__metric-value" key={value}>{value}</span></dd>
    <small>{detail}</small>
  </div>;
}
function DagMetrics({snapshot,status,lastSupply}:DagState) {
  const countTime = snapshot ? timeLabel(snapshot.countObservedAt) : "";
  const metricTime = snapshot?.metricsObservedAt ? timeLabel(snapshot.metricsObservedAt) : "";
  const prefix = status === "live" ? "" : "Last observed · ";
  const retainedSupply = snapshot && lastSupply?.genesis === snapshot.genesis ? lastSupply : undefined;
  const supplyValue = snapshot?.indexedSupplySompi ?? retainedSupply?.sompi;
  const supplyDetail = snapshot?.indexedSupplySompi !== undefined
    ? prefix + "Sampled UTXO sum · " + metricTime
    : retainedSupply ? "Last verified · updating · " + timeLabel(retainedSupply.observedAt) : "Verified funds sample unavailable";
  return <dl className="qaspa-dag__metrics">
    <LiveMetric label="Hashrate" value={snapshot?.hashrateHps === undefined ? "—" : formatHashrate(snapshot.hashrateHps)}
      detail={snapshot?.hashrateHps === undefined ? "Node estimate unavailable" : prefix + "Node estimate · " + metricTime} testId="dag-hashrate"/>
    <LiveMetric label="Indexed blocks" value={snapshot ? formatUnsigned(snapshot.indexedBlocks) : "—"}
      detail={snapshot ? prefix + "Count at " + countTime : "Awaiting source"} testId="dag-count"/>
    <LiveMetric label="Indexed supply" value={supplyValue === undefined ? "—" : formatIndexedSupply(supplyValue)}
      detail={supplyDetail} testId="dag-supply"/>
    <LiveMetric label="Indexed BPS" value={snapshot?.indexedBps === undefined ? "—" : snapshot.indexedBps.toFixed(2)}
      detail={snapshot?.indexedBps === undefined ? "Awaiting two count samples" : prefix + "Sampled indexed blocks/s · " + countTime} testId="dag-bps"/>
  </dl>;
}
function BlockDetails({block}:{block:DagBlock}) {
  return <div className="qaspa-dag__details" data-testid="dag-details">
    <h2>Selected block</h2>
    <dl>
      <dt>Hash</dt><dd><code>{block.hash}</code></dd>
      <dt>DAA score</dt><dd>{formatUnsigned(block.daaScore)}</dd>
      <dt>Timestamp</dt><dd>{new Date(Number(block.timestampMs)).toISOString()}</dd>
      <dt>Direct parents</dt><dd>{block.parents.length===0?"None":block.parents.map(p=><code key={p}>{p}</code>)}</dd>
    </dl>
  </div>;
}
function EmptyGraph({status}:Pick<DagState,"status">) {
  return <div className="qaspa-dag__empty">{status==="loading"?"Connecting to the development network…":"Live data is currently unavailable"}</div>;
}
const noSelection = () => {};
export function LiveDagPanel({source=fetchDagSnapshot}:{source?:DagSource}={}) {
  const state=useDag(source);
  return <section className="rr-home-section qaspa-dag" id="live-blockdag" aria-labelledby="qaspa-dag-title">
    <div className="qaspa-dag__heading"><div><p>THE NETWORK IN MOTION</p><h2 id="qaspa-dag-title">Live BlockDAG</h2></div><p>Real blocks. Real connections.</p></div>
    <div className="qaspa-dag__card">
      <DagStatus {...state}/>
      <div className="qaspa-dag__preview">
        {state.snapshot?<KgiGraph snapshot={state.snapshot} interactive={false} scale={0.95} offset={0} selected={null} onSelect={noSelection}/>:<EmptyGraph status={state.status}/>}
        <a className="qaspa-dag__expand" href="/dag/" target="_blank" rel="noopener noreferrer">Explore BlockDAG <span aria-hidden="true">↗</span></a>
      </div>
      <DagMetrics {...state}/>
    </div>
    <p className="qaspa-dag__note">Controlled DevNet, not a public testnet or mainnet. Indexed totals include genesis and can change after a reset. Lines show direct parents inside the displayed window.</p>
  </section>;
}
export function LiveDagPage({source=fetchDagSnapshot}:{source?:DagSource}={}) {
  const state=useDag(source);
  const {snapshot,status}=state;
  const [scale,setScale]=useState(0.6);
  const [offset,setOffset]=useState(0);
  const [selection,setSelection]=useState<{genesis:string;hash:string}|null>(null);
  const selected=snapshot&&selection?.genesis===snapshot.genesis?snapshot.blocks.find(b=>b.hash===selection.hash):undefined;
  const genesis=snapshot?.genesis;
  const select=useCallback((hash:string)=>{
    if(genesis) { setSelection(hash?{genesis,hash}:null); setOffset(0); }
  },[genesis]);
  useEffect(()=>{
    if(selection&&!selected){setSelection(null);setOffset(0);}
  },[selection,selected]);
  const zoom=(delta:number)=>setScale(s=>Math.max(0.2,Math.min(1.2,Math.round((s+delta)*10)/10)));
  const pan=(delta:number)=>setOffset(n=>Math.max(-64,Math.min(64,n+delta)));
  return <main id="content" className="rr-landing qaspa-dag-full qaspa-dag" aria-labelledby="qaspa-dag-page-title">
    <header className="qaspa-dag-full__header">
      <a href="/" className="qaspa-dag__control">← Qaspa</a>
      <h1 id="qaspa-dag-page-title">Live BlockDAG</h1>
      <ThemeToggle/>
    </header>
    <DagStatus {...state}/>
    <div className="qaspa-dag__toolbar" aria-label="Graph controls">
      <button onClick={()=>zoom(.1)} type="button" aria-label="Zoom in">＋</button>
      <button onClick={()=>zoom(-.1)} type="button" aria-label="Zoom out">−</button>
      <button onClick={()=>pan(-3)} type="button" aria-label="Pan left">←</button>
      <button onClick={()=>pan(3)} type="button" aria-label="Pan right">→</button>
      <button onClick={()=>{setOffset(0);setSelection(null);}} type="button">Back to latest</button>
      <label className="qaspa-dag__select">Inspect block
        <select value={selected?.hash??""} onChange={e=>select(e.target.value)} aria-label="Inspect block">
          <option value="">Select a block</option>
          {snapshot?.blocks.map(block=><option key={block.hash} value={block.hash}>{block.hash.slice(0,12)}… · DAA {formatUnsigned(block.daaScore)}</option>)}
        </select>
      </label>
    </div>
    <div className="qaspa-dag-full__scene">
      {snapshot?<KgiGraph snapshot={snapshot} interactive scale={scale} offset={offset} selected={selected?.hash??null} onSelect={select}/>:<EmptyGraph status={status}/>}
      {selected&&<aside className="qaspa-dag-full__details">
        <button type="button" onClick={()=>setSelection(null)} aria-label="Close block details">×</button>
        <BlockDetails block={selected}/>
      </aside>}
    </div>
    <DagMetrics {...state}/>
    <p className="qaspa-dag__note">DevNet · Neutral block color: consensus color is not reported · <a href="https://github.com/kaspa-live/kaspa-graph-inspector" rel="noopener noreferrer" target="_blank">Kaspa Graph Inspector (ISC)</a></p>
  </main>;
}
