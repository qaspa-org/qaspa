"use client";
import { useCallback, useEffect, useState, type ComponentType, type ReactNode } from "react";
import { formatUnsigned, type DagBlock } from "../domain/snapshot";
import type { DagState } from "../application/use-dag";
import type { KgiGraphProps } from "./kgi-graph";
import { DagStatus, DagMetrics, EmptyGraph } from "./live-dag-view";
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
export function LiveDagFull({state,Graph,themeControl,homeHref="/"}:{state:DagState;Graph:ComponentType<KgiGraphProps>;themeControl:ReactNode;homeHref?:string}) {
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
  const zoom=(delta:number)=>setScale(s=>Math.max(0.1,Math.min(1.2,Math.round((s+delta)*10)/10)));
  const pan=(delta:number)=>setOffset(n=>Math.max(-64,Math.min(64,n+delta)));
  return <main id="content" className="qaspa-dag-full qaspa-dag" aria-labelledby="qaspa-dag-page-title">
    <header className="qaspa-dag-full__header">
      <a href={homeHref} className="qaspa-dag__control">← Qaspa</a>
      <h1 id="qaspa-dag-page-title">Live BlockDAG</h1>
      {themeControl}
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
      {snapshot?<Graph snapshot={snapshot} interactive scale={scale} offset={offset} selected={selected?.hash??null} onSelect={select}/>:<EmptyGraph status={status}/>}
      {selected&&<aside className="qaspa-dag-full__details">
        <button type="button" onClick={()=>setSelection(null)} aria-label="Close block details">×</button>
        <BlockDetails block={selected}/>
      </aside>}
    </div>
    <DagMetrics {...state}/>
    <p className="qaspa-dag__note">DevNet · Neutral block color: consensus color is not reported · <a href="https://github.com/kaspa-live/kaspa-graph-inspector" rel="noopener noreferrer" target="_blank">Kaspa Graph Inspector (ISC)</a></p>
  </main>;
}
