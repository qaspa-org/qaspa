import { DAG_WINDOW,parseDagBlock,windowHeights,type DagBlock,type DagGraph,type DagSnapshot } from "./snapshot";
const MAX_AGE_MS=30_000;
type Observed={block:DagBlock;until:number};
function compare(a:DagBlock,b:DagBlock){
  const x=BigInt(a.daaScore),y=BigInt(b.daaScore);
  return x===y?(a.hash<b.hash?1:a.hash>b.hash?-1:0):x>y?-1:1;
}

/** REST owns indexed facts. Node observations are a bounded render-only overlay. */
export class LiveBlocks {
  private base:DagSnapshot|null=null;
  private session:string|null=null;
  private pending=new Map<string,Observed>();
  private metadata=new Map<string,{blueScore?:string;txCount?:number;until:number}>();
  resetStream(){this.pending.clear();this.metadata.clear();this.session=null;}
  get indexed(){return this.base;}
  get nextExpiry(){return this.pending.size?Math.min(...Array.from(this.pending.values(),entry=>entry.until)):undefined;}

  reconcile(snapshot:DagSnapshot,now:number):DagGraph {
    if(this.base&&(snapshot.genesis!==this.base.genesis||
      BigInt(snapshot.indexedBlocks)<BigInt(this.base.indexedBlocks)))this.resetStream();
    this.base=snapshot;
    const indexed=new Set(snapshot.blocks.map(block=>block.hash));
    for(const [hash,entry] of this.pending)if(indexed.has(hash)||entry.until<=now)this.pending.delete(hash);
    // The authoritative window wins if a previously unseen relationship conflicts.
    try{return this.graph(now)!;}catch{this.resetStream();return snapshot;}
  }

  observe(event:unknown,now:number):boolean {
    if(!this.base||typeof event!=="object"||event===null||!("dag" in event))return false;
    const dag=event.dag;
    if(typeof dag!=="object"||dag===null||!("genesis" in dag)||dag.genesis!==this.base.genesis||
      !("session" in dag)||typeof dag.session!=="string"||!/^[a-f0-9]{32}$/.test(dag.session)||
      !("block_hash" in event)||typeof event.block_hash!=="string")return false;
    let block:DagBlock;
    try{block=parseDagBlock(dag,this.base.genesis);}catch{return false;}
    if(block.hash!==event.block_hash)return false;
    const blue = "blueScore" in event ? event.blueScore : undefined;
    const blueScore = typeof blue === "string" && /^(0|[1-9][0-9]{0,19})$/.test(blue) && BigInt(blue) <= 18446744073709551615n ? blue : typeof blue === "number" && Number.isSafeInteger(blue) && blue >= 0 ? String(blue) : undefined;
    const txCount = "txCount" in event && typeof event.txCount === "number" && Number.isSafeInteger(event.txCount) && event.txCount >= 0 ? event.txCount : undefined;
    block = {...block, blueScore, txCount};
    const changedSession=this.session!==dag.session;
    if(changedSession){this.resetStream();this.session=dag.session;}
    if(this.base.blocks.some(b=>b.hash===block.hash)||this.pending.has(block.hash))return changedSession;
    const oldest=[...this.base.blocks].sort(compare).at(-1)!;
    if(this.base.blocks.length===DAG_WINDOW&&compare(block,oldest)>0)return changedSession;
    this.pending.set(block.hash,{block,until:now+MAX_AGE_MS});
    this.metadata.set(block.hash,{blueScore,txCount,until:now+MAX_AGE_MS});
    if(this.metadata.size>DAG_WINDOW)this.metadata.delete(this.metadata.keys().next().value!);

    try{this.graph(now);}catch{this.pending.delete(block.hash);this.metadata.delete(block.hash);return changedSession;}
    // Arrival order is not DAG rank. A delayed low-ranked notification must
    // not evict a higher-ranked block already visible in the live window.
    if(this.pending.size>DAG_WINDOW){
      const oldestPending=[...this.pending.values()].sort((a,b)=>compare(a.block,b.block)).at(-1)!;
      this.pending.delete(oldestPending.block.hash);
    }
    return changedSession||this.pending.has(block.hash);
  }

  graph(now:number):DagGraph|null {
    if(!this.base)return null;
    for(const [hash,entry] of this.pending)if(entry.until<=now)this.pending.delete(hash);
    for(const [hash,entry] of this.metadata)if(entry.until<=now)this.metadata.delete(hash);
    const combined=new Map(this.base.blocks.map(block=>{const meta=this.metadata.get(block.hash);return [block.hash,meta?{...block,blueScore:meta.blueScore,txCount:meta.txCount}:block] as const;}));
    for(const [hash,entry] of this.pending)if(!combined.has(hash))combined.set(hash,entry.block);
    const blocks=[...combined.values()].sort(compare).slice(0,DAG_WINDOW);
    windowHeights(blocks);
    return {genesis:this.base.genesis,blocks};
  }
}
