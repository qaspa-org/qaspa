"use client";
import { useCallback,useEffect,useState,type ComponentType,type ReactNode } from "react";
import { formatUnsigned,networkLabel,type DagBlock,type DagGraph } from "../domain/snapshot";
import type { DagState } from "../application/use-dag";
import type { KgiGraphProps } from "./kgi-graph";
import { EmptyGraph } from "./live-dag-view";
import { QaspaLogo } from "./qaspa-logo";

// Canvas + right-hand floating controls, based on the upstream KGI App,
// Sidebar, ScaleButtons and TrackButton at 85da9f7. No dashboard chrome.
function BlockDetails({block,blockHref}:{block:DagBlock;blockHref?:(hash:string)=>string}) {
  const hashValue=(hash:string)=>blockHref?<a href={blockHref(hash)}><code>{hash}</code></a>:<code>{hash}</code>;
  return <div className="qaspa-dag__details" data-testid="dag-details">
    <h2>Selected block</h2><dl>
      <dt>Hash</dt><dd>{hashValue(block.hash)}</dd>
      <dt>DAA score</dt><dd>{formatUnsigned(block.daaScore)}</dd>
      <dt>Timestamp</dt><dd>{new Date(Number(block.timestampMs)).toISOString()}</dd>
      <dt>Direct parents</dt><dd>{block.parents.length===0?"None":block.parents.map(p=><span key={p}>{hashValue(p)}</span>)}</dd>
    </dl>
  </div>;
}

export function LiveDagFull({state,Graph,themeControl,homeHref="/",blockHref}:{state:DagState;Graph:ComponentType<KgiGraphProps>;themeControl:ReactNode;homeHref?:string;blockHref?:(hash:string)=>string}) {
  const [scale,setScale]=useState(.4);
  const [offset,setOffset]=useState(0);
  const [frozen,setFrozen]=useState<DagGraph|null>(null);
  const [selection,setSelection]=useState<string|null>(null);
  const live=state.graph??state.snapshot;
  const snapshot=frozen&&live?.genesis===frozen.genesis?frozen:live;
  const selected=snapshot?.blocks.find(b=>b.hash===selection);
  const tracking=!frozen;
  const resume=()=>{setFrozen(null);setSelection(null);setOffset(0);};
  const select=useCallback((hash:string)=>{
    if(hash&&snapshot){setFrozen(snapshot);setSelection(hash);setOffset(0);}
    else setSelection(null);
  },[snapshot]);
  useEffect(()=>{if(frozen&&live?.genesis!==frozen.genesis){setFrozen(null);setSelection(null);setOffset(0);}},[frozen,live?.genesis]);
  const zoom=(delta:number)=>setScale(s=>Math.max(.1,Math.min(1.2,Math.round((s+delta)*10)/10)));
  const pan=(delta:number)=>{if(snapshot){setFrozen(snapshot);setOffset(n=>Math.max(-64,Math.min(64,n+delta)));}};
  return <main id="content" className="qaspa-dag-full qaspa-dag" aria-label="Live BlockDAG">
    <div className="qaspa-dag-full__scene">
      {snapshot?<Graph snapshot={snapshot} interactive scale={scale} offset={offset} selected={selected?.hash??null} onSelect={select}/>:<EmptyGraph status={state.status}/>}
    </div>
    <div className="qaspa-dag-full__live qaspa-dag__status" data-status={state.status}>
      <span className="qaspa-dag__dot" aria-hidden="true"/>
      <strong role="status">{state.status==="live"?(tracking?"Live":"Paused"):state.status==="loading"?"Connecting":state.status==="delayed"?"Reconnecting":"Unavailable"}</strong>
      {live&&networkLabel(live.genesis)&&<span>{networkLabel(live.genesis)}</span>}
    </div>
    <aside className="qaspa-dag-full__sidebar" aria-label="Graph controls">
      <div className="qaspa-dag-full__top">
        <a className="qaspa-dag-full__brand" href={homeHref} aria-label="Back to Qaspa" title="Back to Qaspa"><QaspaLogo className="qaspa-dag-full__logo"/></a>
        {themeControl}
      </div>
      <div className="qaspa-dag-full__bottom">
        <div className="qaspa-dag-full__zoom" aria-label="Zoom">
          <button type="button" aria-label="Zoom in" disabled={scale>=1.2} onClick={()=>zoom(.1)}>+</button>
          <button type="button" aria-label="Zoom out" disabled={scale<=.1} onClick={()=>zoom(-.1)}>−</button>
        </div>
        <div className="qaspa-dag-full__zoom" aria-label="Pan">
          <button type="button" aria-label="Pan left" onClick={()=>pan(-3)}>←</button>
          <button type="button" aria-label="Pan right" onClick={()=>pan(3)}>→</button>
        </div>
        <button className="qaspa-dag-full__track" type="button" aria-label={tracking?"Pause tracking":"Back to latest"}
          title={tracking?"Pause tracking":"Back to latest"} disabled={!snapshot}
          onClick={()=>tracking?setFrozen(snapshot):resume()}>{tracking?"Ⅱ":"▶"}</button>
        <details className="qaspa-dag-full__inspect">
          <summary aria-label="Choose a block" title="Choose a block">⌕</summary>
          <label>Inspect block<select aria-label="Inspect block" value={selected?.hash??""} onChange={e=>{select(e.target.value);e.currentTarget.closest("details")?.removeAttribute("open");}}>
            <option value="">Select a block</option>
            {snapshot?.blocks.map(block=><option key={block.hash} value={block.hash}>{block.hash.slice(0,12)}… · DAA {formatUnsigned(block.daaScore)}</option>)}
          </select></label>
        </details>
      </div>
    </aside>
    {selected&&<aside className="qaspa-dag-full__details">
      <button type="button" onClick={()=>setSelection(null)} aria-label="Close block details">×</button>
      <BlockDetails block={selected} blockHref={blockHref}/>
    </aside>}
    <a className="qaspa-dag-full__attribution" href="https://github.com/kaspa-live/kaspa-graph-inspector" rel="noopener noreferrer" target="_blank">KGI · ISC</a>
  </main>;
}
