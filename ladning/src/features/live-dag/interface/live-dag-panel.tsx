"use client";
import { useEffect, useRef, useState } from "react";
import { useDag } from "../application/use-dag";
import { formatUnsigned, type DagSource, type DagBlock } from "../domain/snapshot";
import { fetchDagSnapshot } from "../infrastructure/http-source";
import { DagGraph, initialCamera } from "./dag-graph";
import "./live-dag.css";

const labels = { loading: "Connecting", live: "Live", delayed: "Delayed", unavailable: "Unavailable" } as const;
const timeLabel = (time: string) => new Date(time).toISOString().slice(11,19) + " UTC";
function BlockDetails({ block }: { block: DagBlock }) {
  return <div className="qaspa-dag__details" data-testid="dag-details">
    <h3>Selected block</h3>
    <dl>
      <dt>Hash</dt><dd><code>{block.hash}</code></dd>
      <dt>DAA score</dt><dd>{formatUnsigned(block.daaScore)}</dd>
      <dt>Timestamp</dt><dd>{new Date(Number(block.timestampMs)).toISOString()}</dd>
      <dt>Direct parents</dt><dd>{block.parents.length === 0 ? "None" : block.parents.map(p => <code key={p}>{p}</code>)}</dd>
    </dl>
  </div>;
}
export function LiveDagPanel({ source = fetchDagSnapshot }: { source?: DagSource } = {}) {
  const { snapshot, status } = useDag(source);
  const [expanded, setExpanded] = useState(false);
  const [camera, setCamera] = useState(initialCamera);
  const [selection, setSelection] = useState<{genesis: string; hash: string} | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const expandButton = useRef<HTMLButtonElement>(null);
  const selected = snapshot && selection?.genesis === snapshot.genesis ? snapshot.blocks.find(b => b.hash === selection.hash) : undefined;
  const latest = snapshot?.blocks.reduce<string>((best,b)=>BigInt(b.daaScore)>BigInt(best)?b.daaScore:best,"0");
  useEffect(() => {
    if (selection && !selected) { setSelection(null); setCamera(initialCamera); }
  }, [selection, selected]);
  useEffect(() => {
    if (!expanded) return;
    const d = dialog.current;
    if (!d) return;
    const oldOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    if (!d.open) d.showModal();
    return () => { if(d.open) d.close(); document.body.style.overflow = oldOverflow; expandButton.current?.focus(); };
  }, [expanded]);
  function close() { setExpanded(false); setCamera(initialCamera); setSelection(null); }
  function select(hash: string) { if(snapshot) setSelection({ genesis: snapshot.genesis, hash }); }
  function pan(x: number, y: number) { setCamera(c => ({ ...c, x: Math.max(-5000, Math.min(5000,c.x+x)), y: Math.max(-5000,Math.min(5000,c.y+y)) })); }
  function zoom(by: number) { setCamera(c=>({ ...c, zoom: Math.max(.5,Math.min(3,c.zoom+by)) })); }
  const statusLine = <div className="qaspa-dag__status" data-status={status}>
    <span className="qaspa-dag__dot" aria-hidden="true"/><strong role="status">{labels[status]}</strong>
    <span>Qaspa DevNet · controlled development network</span>
    {snapshot && <time dateTime={snapshot.observedAt}>Updated {timeLabel(snapshot.observedAt)}</time>}
  </div>;
  const empty = <div className="qaspa-dag__empty">{status === "loading" ? "Connecting to the development network…" : "Live data is currently unavailable"}</div>;
  return (
    <section className="rr-home-section qaspa-dag" id="live-blockdag" aria-labelledby="qaspa-dag-title">
      <div className="qaspa-dag__heading"><div><p>THE NETWORK IN MOTION</p><h2 id="qaspa-dag-title">Live BlockDAG</h2></div><p>Real blocks. Real connections. Independent proof of work.</p></div>
      <div className="qaspa-dag__card">
        {statusLine}
        <div className="qaspa-dag__preview">
          {!expanded && (snapshot ? <DagGraph snapshot={snapshot} interactive={false} camera={initialCamera} selected={null} onSelect={select}/> : empty)}
          <button ref={expandButton} className="qaspa-dag__expand" type="button" onClick={()=>setExpanded(true)} aria-label="Expand live BlockDAG">Explore BlockDAG <span aria-hidden="true">↗</span></button>
        </div>
        <dl className="qaspa-dag__metrics">
          <div><dt>Indexed blocks</dt><dd data-testid="dag-count">{snapshot ? formatUnsigned(snapshot.indexedBlocks) : "—"}</dd><small>{snapshot ? "Count at " + timeLabel(snapshot.countObservedAt) : "Awaiting source"}</small></div>
          <div><dt>Latest indexed DAA score</dt><dd>{latest === undefined ? "—" : formatUnsigned(latest)}</dd><small>Not a block count</small></div>
          <div><dt>Blocks in window</dt><dd>{snapshot?.blocks.length ?? "—"}</dd><small>Recent indexed DAG</small></div>
        </dl>
      </div>
      <p className="qaspa-dag__note">Controlled DevNet, not a public testnet or mainnet. Indexed totals include genesis and can change after a reset. Lines show direct parents inside the displayed window.</p>
      <dialog ref={dialog} className="qaspa-dag__dialog" aria-label="Live BlockDAG explorer" onCancel={e=>{e.preventDefault();close();}}>
        {expanded && <>
          <header><h2>Live BlockDAG</h2><button type="button" onClick={close} autoFocus>Close <span aria-hidden="true">×</span></button></header>
          {statusLine}
          <div className="qaspa-dag__toolbar" aria-label="Graph controls">
            <button type="button" onClick={()=>zoom(.25)} aria-label="Zoom in">＋</button>
            <button type="button" onClick={()=>zoom(-.25)} aria-label="Zoom out">−</button>
            <button type="button" onClick={()=>pan(-180,0)} aria-label="Pan left">←</button>
            <button type="button" onClick={()=>pan(180,0)} aria-label="Pan right">→</button>
            <button type="button" onClick={()=>pan(0,-100)} aria-label="Pan up">↑</button>
            <button type="button" onClick={()=>pan(0,100)} aria-label="Pan down">↓</button>
            <button type="button" onClick={()=>{setCamera(initialCamera);setSelection(null)}}>Back to latest</button>
          </div>
          <div className="qaspa-dag__expanded-graph">{snapshot ? <DagGraph snapshot={snapshot} interactive camera={camera} selected={selected?.hash??null} onSelect={select}/> : empty}</div>
          {selected ? <BlockDetails block={selected}/> : <p className="qaspa-dag__note">Select a block to inspect its hash and direct parents</p>}
        </>}
      </dialog>
    </section>
  );
}
