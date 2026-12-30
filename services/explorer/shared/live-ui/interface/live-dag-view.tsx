"use client";
import { useEffect, useState, type ComponentType, type ReactNode } from "react";
import type { DagState } from "../application/use-dag";
import type { KgiGraphProps } from "./kgi-graph";
import { formatUnsigned, formatIndexedSupply, formatHashrate, networkLabel } from "../domain/snapshot";
import { RollingValue } from "./rolling-value";
const labels = {loading:"Connecting",live:"Live",delayed:"Delayed",unavailable:"Unavailable"} as const;
const timeLabel = (time:string) => new Date(time).toISOString().slice(11,19)+" UTC";
export function DagStatus({ status, snapshot }:DagState) {
  const network = networkLabel(snapshot?.genesis);
  return <div className="qaspa-dag__status" data-status={status}>
    <span className="qaspa-dag__dot" aria-hidden="true"/><strong role="status">{labels[status]}</strong>
    {network&&<span>{network}</span>}
  </div>;
}
function LiveMetric({label,value,detail,testId,children}:{label:string;value:string;detail:string;testId:string;children?:ReactNode}) {
  return <div className="qaspa-dag__metric"><dt>{label}</dt>
    <dd data-testid={testId} data-value={value} title={detail}>{children ?? <RollingValue value={value}/>}</dd>
    {detail.startsWith("Last")&&<small>{detail.startsWith("Last verified")?"Updating":"Last observed"}</small>}
  </div>;
}
// Step through confirmed count increases. Never predict blocks between samples.
function IndexedCounter({count, live}: {count: string; live: boolean}) {
  const target = BigInt(count);
  const [displayed, setDisplayed] = useState(target);
  const remaining = target - displayed;
  const animate = live && remaining > 0n && remaining <= 256n;
  const delay = animate ? Math.max(16, Math.min(220, 2600 / Number(remaining))) : 0;
  useEffect(() => {
    if (target === displayed) return;
    if (!animate || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setDisplayed(target);
      return;
    }
    const timer = window.setTimeout(() => setDisplayed(displayed + 1n), delay);
    return () => window.clearTimeout(timer);
  }, [animate, delay, displayed, target]);
  return <RollingValue value={formatUnsigned((animate ? displayed : target).toString())}/>;
}
export function DagMetrics({snapshot,status,lastSupply}:DagState) {
  const countTime = snapshot ? timeLabel(snapshot.countObservedAt) : "";
  const metricTime = snapshot?.metricsObservedAt ? timeLabel(snapshot.metricsObservedAt) : "";
  const prefix = status === "live" ? "" : "Last observed · ";
  const retainedSupply = snapshot && lastSupply?.genesis === snapshot.genesis ? lastSupply : undefined;
  const supplyValue = snapshot?.indexedSupplySompi ?? retainedSupply?.sompi;
  const supplyDetail = snapshot?.indexedSupplySompi !== undefined
    ? prefix + "Sampled UTXO sum" + (snapshot.supplyObservedAt ? " · " + timeLabel(snapshot.supplyObservedAt) : "")
    : retainedSupply ? "Last verified · updating · " + timeLabel(retainedSupply.observedAt) : "Verified funds sample unavailable";
  return <dl className="qaspa-dag__metrics">
    <LiveMetric label="Hashrate" value={snapshot?.hashrateHps === undefined ? "—" : formatHashrate(snapshot.hashrateHps)}
      detail={snapshot?.hashrateHps === undefined ? "Node estimate unavailable" : prefix + "Node estimate · " + metricTime} testId="dag-hashrate"/>
    <LiveMetric label="Indexed blocks" value={snapshot ? formatUnsigned(snapshot.indexedBlocks) : "—"}
      detail={snapshot ? prefix + "Count at " + countTime : "Awaiting source"} testId="dag-count">
      {snapshot && <IndexedCounter key={snapshot.genesis} count={snapshot.indexedBlocks} live={status === "live"}/>}
    </LiveMetric>
    <LiveMetric label="Indexed supply" value={supplyValue === undefined ? "—" : formatIndexedSupply(supplyValue).replace(/ QASPA$/, "")}
      detail={supplyDetail} testId="dag-supply"/>
    <LiveMetric label="Indexed BPS" value={snapshot?.indexedBps === undefined ? "—" : snapshot.indexedBps.toFixed(2)}
      detail={snapshot?.indexedBps === undefined ? "Awaiting two count samples" : prefix + "Rolling indexed blocks/s · " + countTime} testId="dag-bps"/>
  </dl>;
}

export function EmptyGraph({status}:Pick<DagState,"status">) {
  return <div className="qaspa-dag__empty">{status==="loading"?"Connecting to the network…":"Live data is currently unavailable"}</div>;
}
const noSelection = () => {};

export function LiveDagPreview({state, Graph, href, showMetrics=true, heading, onBlockClick, actionBelow=false}:{state:DagState;Graph:ComponentType<KgiGraphProps>;href:string;showMetrics?:boolean;heading?:ReactNode;onBlockClick?:(hash:string)=>void;actionBelow?:boolean}) {
  const graph=state.graph??state.snapshot;
  const action=<a className="qaspa-dag__expand" href={href} target="_blank" rel="noopener noreferrer">Explore BlockDAG <span aria-hidden="true">↗</span></a>;
  return <div className="qaspa-dag__live">
    <div className="qaspa-dag__heading">{heading}<DagStatus {...state}/></div>
    <div className="qaspa-dag__preview">
      {graph?<Graph snapshot={graph} interactive={false} clickable={!!onBlockClick} scale={0.95} offset={0} selected={null} onSelect={onBlockClick??noSelection}/>:<EmptyGraph status={state.status}/>}
      {!actionBelow&&action}
    </div>
    {actionBelow&&<div className="qaspa-dag__action">{action}</div>}
    {showMetrics&&<DagMetrics {...state}/>}
  </div>;
}
