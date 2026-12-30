"use client";
import { useEffect, useState, type RefObject } from "react";
import { snapshotLifetime, type DagGraph, type DagSnapshot, type DagSource } from "../domain/snapshot";
import { LiveBlocks } from "../domain/live-blocks";
import { LiveTransactions } from "../domain/live-transactions";
import type { ActivityTransaction } from "../domain/snapshot";
type SupplySample = { genesis: string; sompi: string; observedAt: string };
export type DagState = { snapshot: DagSnapshot | null; status: "loading" | "live" | "delayed" | "unavailable"; lastSupply?: SupplySample; graph?: DagGraph; transactions?: readonly ActivityTransaction[]; indexedTransactions?: readonly ActivityTransaction[] };
/** Verified node headers are render-only observations. Indexed facts come from REST. */
export type SubscribeDagHints = (wake: (event?: unknown) => void) => () => void;
export const DAG_MIN_REFRESH_MS = 200;
const FALLBACK_MS = 3000;
const HINT_TTL_MS = 3000;

function acceptSnapshot(previous: DagState, snapshot: DagSnapshot): DagState {
  const lastSupply = snapshot.indexedSupplySompi !== undefined && snapshot.supplyObservedAt
    ? { genesis: snapshot.genesis, sompi: snapshot.indexedSupplySompi, observedAt: snapshot.supplyObservedAt }
    : previous.lastSupply?.genesis === snapshot.genesis ? previous.lastSupply : undefined;
  return { snapshot, status: "live", ...(lastSupply ? { lastSupply } : {}) };
}

export function useDag(source: DagSource, subscribe?: SubscribeDagHints, viewport?: RefObject<HTMLElement | null>): DagState {
  const [state,setState]=useState<DagState>({snapshot:null,status:"loading"});
  useEffect(()=>{
    setState({snapshot:null,status:"loading"});
    const target=viewport?.current;
    const observeViewport=target && typeof IntersectionObserver!=="undefined";
    let onScreen=!observeViewport, running=false;
    let disposed=false, lastStart=-Infinity, queued=false;
    const active=()=>!disposed && onScreen && !document.hidden;
    let timer:ReturnType<typeof setTimeout>|undefined;
    let expiry:ReturnType<typeof setTimeout>|undefined;
    let overlayExpiry:ReturnType<typeof setTimeout>|undefined;
    let controller:AbortController|null=null;
    let unsubscribe:(()=>void)|undefined;
    const pending=new Map<string,number>();
    const liveBlocks=new LiveBlocks();
    const liveTransactions=new LiveTransactions();
    const scheduleOverlayExpiry=()=>{
      clearTimeout(overlayExpiry);
      const next=liveBlocks.nextExpiry;
      if(active()&&next!==undefined)overlayExpiry=setTimeout(showGraph,Math.max(1,next-performance.now()));
    };
    const showGraph=()=>{
      const graph=liveBlocks.graph(performance.now());
      if(graph)setState(s=>({...s,graph}));
      scheduleOverlayExpiry();
    };

    let known=new Set<string>();
    let previousGenesis:string|undefined;
    const delayed=()=>setState(s=>({...s,status:s.snapshot?"delayed":"unavailable"}));
    const stop=()=>{
      clearTimeout(timer);clearTimeout(expiry);clearTimeout(overlayExpiry);
      controller?.abort();controller=null;
      unsubscribe?.();unsubscribe=undefined;
      pending.clear();queued=false;liveBlocks.resetStream();
    };
    const schedule=(delay:number)=>{
      clearTimeout(timer);
      if(!active()||controller)return;
      timer=setTimeout(poll,Math.max(delay,DAG_MIN_REFRESH_MS-(performance.now()-lastStart)));
    };
    const wake=(event?:unknown)=>{
      if(!active())return;
      if(event===undefined){liveBlocks.resetStream();showGraph();}
      else if(liveBlocks.observe(event,performance.now())) {
        liveTransactions.observe(event,performance.now());
        setState(s=>({...s,transactions:liveTransactions.reconcile(s.snapshot?.transactions,performance.now())}));
        showGraph();
      }
      const hash=typeof event==="string"?event:typeof event==="object"&&event!==null&&"block_hash" in event?event.block_hash:undefined;
      if(typeof hash==="string"&&/^[a-f0-9]{64}$/.test(hash)){
        if(known.has(hash)||pending.has(hash))return;
        pending.set(hash,performance.now()+HINT_TTL_MS);
        if(pending.size>64)pending.delete(pending.keys().next().value!);
      }
      queued=true;
      schedule(0);
    };
    async function poll(){
      if(!active()||controller)return;
      queued=false;lastStart=performance.now();
      const request=new AbortController();controller=request;
      const deadline=setTimeout(()=>request.abort(),8000);
      try{
        const snapshot=await source(request.signal);
        if(active()&&controller===request&&!request.signal.aborted){
          const lifetime=snapshotLifetime(snapshot,Date.now());
          if(!lifetime)throw new Error("Expired DAG observation");
          if(previousGenesis && previousGenesis!==snapshot.genesis)liveTransactions.reset();
          previousGenesis=snapshot.genesis;
          known=new Set(snapshot.blocks.map(b=>b.hash));
          for(const hash of known)pending.delete(hash);
          clearTimeout(expiry);
          const graph=liveBlocks.reconcile(snapshot,performance.now());
          scheduleOverlayExpiry();
          const transactions = liveTransactions.reconcile(snapshot.transactions,performance.now());
          setState(previous=>({...acceptSnapshot(previous,snapshot),graph, transactions, indexedTransactions:liveTransactions.indexed()}));

          expiry=setTimeout(delayed,lifetime);
        }else if(active()&&controller===request)delayed();
      }catch{
        if(active()&&controller===request){showGraph();delayed();}
      }finally{
        clearTimeout(deadline);
        if(controller===request){
          controller=null;
          const now=performance.now();
          for(const [hash,until] of pending)if(until<=now)pending.delete(hash);
          schedule(queued||pending.size?DAG_MIN_REFRESH_MS:FALLBACK_MS);
        }
      }
    }
    function visibility(){
      const next=active();
      if(next===running)return;
      running=next;
      if(!next) {
        stop();
        setState(s=>({...s,graph:s.snapshot??undefined,status:s.snapshot?"delayed":"loading"}));
      } else {
        unsubscribe=subscribe?.(wake);
        void poll();
      }
    }
    const observer=observeViewport ? new IntersectionObserver(([entry])=>{
      onScreen=entry.isIntersecting;
      visibility();
    }, {rootMargin:"240px 0px"}) : undefined;
    if(observer&&target)observer.observe(target);
    document.addEventListener("visibilitychange",visibility);
    visibility();
    return()=>{disposed=true;observer?.disconnect();stop();document.removeEventListener("visibilitychange",visibility);};
  },[source,subscribe,viewport]);
  return state;
}
