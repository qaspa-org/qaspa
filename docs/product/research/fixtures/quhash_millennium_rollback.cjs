// Run: node docs/product/research/fixtures/quhash_millennium_rollback.cjs
// Research only: fixed seed, no real coins or consensus changes.
function run() {
  "use strict";
  const assert=(p,m)=>{if(!p)throw Error(m)};
  const eq=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
  const sorted=s=>[...s].sort((a,b)=>a-b);
  let seed=0x51415350;
  const rng=n=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return Math.floor(seed/4294967296*n)};
  // Independent logical model of the proposed frame rollback. Each record is created at most once
  // on a forward history; branches can share the prefix. This is not the frame wire/hash/DB protocol.
  function markers(q) {
    const plus=new Set(q.filter(e=>e.p).map(e=>e.x));
    return new Set(q.filter(e=>!e.p&&plus.has(e.x)).map(e=>e.x));
  }
  function decode(q) {
    const s=new Set();for(const e of q)e.p?s.add(e.x):s.delete(e.x);return s;
  }
  function transition(p,edits) {
    const q=p.map(e=>({...e,old:true})), idx=markers(p), live=decode(p);
    for(const e of edits){
      assert(live.has(e.x)!==e.p,"illegal");
      if(e.p)live.add(e.x);else{live.delete(e.x);idx.add(e.x)}
      q.push({...e,old:false});
      if(!e.p){const k=Math.min(6,q.length);for(let i=0;i<k;i++){
        const h=q.shift();
        if(h.p){if(idx.has(h.x))idx.delete(h.x);else q.push({p:true,x:h.x,old:false})}
      }}
    }
    assert(eq(sorted(idx),sorted(markers(q))),"forward index");
    assert(eq(sorted(live),sorted(decode(q))),"forward decoded set");
    const s=q.filter(e=>e.old),a=q.filter(e=>!e.old);
    assert(q.slice(0,s.length).every(e=>e.old),"original prefix");
    const c=p.slice(0,p.length-s.length);
    assert(eq(s.map(({p,x})=>({p,x})),p.slice(c.length)),"original suffix");
    const back=new Set(idx),aSigns=new Set(a.map(e=>e.x));
    for(const e of a)if(!e.p)back.delete(e.x);
    if(s.length){for(const e of c)if(e.p&&!aSigns.has(e.x))back.add(e.x)}
    else {const minus=new Set(c.filter(e=>!e.p).map(e=>e.x));for(const e of c)if(e.p&&minus.has(e.x))back.add(e.x)}
    assert(eq(sorted(back),sorted(markers(p))),"rollback mismatch");
    return {q:q.map(({p,x})=>({p,x})),emptyS:!s.length,c:c.length,a:a.length};
  }
  let q=[],next=0,transitions=0,emptyS=0,nonemptyS=0,mixed=0,rotations=0,branchPairs=0,fullyDrained=0;
  function edits(p,max,limit=500) {
    const live=decode(p),es=[];
    for(let i=0;i<max;i++){
      const del=live.size>0&&(live.size>=limit||rng(100)<53);
      const x=del?[...live][rng(live.size)]:next++;
      if(del)live.delete(x);else live.add(x);
      es.push({p:!del,x});
    }return es;
  }
  function check(p,es) {
    const r=transition(p,es);transitions++;
    if(r.emptyS)emptyS++;else nonemptyS++;
    if(es.some(e=>e.p)&&es.some(e=>!e.p))mixed++;
    rotations+=r.c;return r.q;
  }
  for(let i=0;i<10000;i++){
    if(i%13===0){const a=check(q,edits(q,1+rng(35))),b=check(q,edits(q,1+rng(35)));check(a,edits(a,1+rng(20)));check(b,edits(b,1+rng(20)));branchPairs++}
    q=check(q,edits(q,1+rng(45)));
    if(i%97===0){const all=[...decode(q)].map(x=>({p:false,x}));q=check(q,all);assert(!q.length,"empty queue after drain");fullyDrained++}
  }
  // Independent immutable incremental Patricia editor vs sorted bulk builder.
  // Use 16-bit keys so exhaustive bit positions and 64k-domain random samples are cheap.
  // Tree labels are canonical structural strings, not hashes, and records include metadata.
  const bit=(k,b)=>(k>>>(15-b))&1;
  const leaf=(k,v)=>({k,v});
  const branch=(b,l,r)=>({b,l,r});
  const rep=t=>t.k!==undefined?t.k:rep(t.l);
  function first(a,b){for(let i=0;i<16;i++)if(bit(a,i)!==bit(b,i))return i;throw Error("duplicate key")}
  function insert(t,k,v){
    if(!t)return leaf(k,v);
    const d=first(rep(t),k);
    if(t.k!==undefined||d<t.b)return bit(k,d)?branch(d,t,leaf(k,v)):branch(d,leaf(k,v),t);
    return bit(k,t.b)?branch(t.b,t.l,insert(t.r,k,v)):branch(t.b,insert(t.l,k,v),t.r);
  }
  // Existing-key replacement uses remove then insert, as in Qaspa full-record diff.
  function remove(t,k,v){
    if(t.k!==undefined){assert(t.k===k&&t.v===v,"wrong removal");return null}
    if(bit(k,t.b)){const r=remove(t.r,k,v);return r?branch(t.b,t.l,r):t.l}
    const l=remove(t.l,k,v);return l?branch(t.b,l,t.r):t.r;
  }
  function bulk(rows){
    if(!rows.length)return null;if(rows.length===1)return leaf(...rows[0]);
    const d=first(rows[0][0],rows.at(-1)[0]),m=rows.findIndex(([k])=>bit(k,d));
    assert(m>0,"bad split");return branch(d,bulk(rows.slice(0,m)),bulk(rows.slice(m)));
  }
  let t=null,map=new Map(),treeChecks=0,replacements=0,undoChecks=0;
  const verify=(t,m)=>assert(eq(t,bulk([...m].sort((a,b)=>a[0]-b[0]))),"incremental vs independent bulk mismatch");
  for(let i=0;i<20000;i++){
    const before=t,old=new Map(map);let k=rng(4096),v=rng(1000000);
    if(map.size&&rng(2)===0)k=[...map.keys()][rng(map.size)];
    const was=map.get(k);
    if(was!==undefined){t=remove(t,k,was);map.delete(k);if(rng(2)===0){t=insert(t,k,v);map.set(k,v);replacements++}}
    else{t=insert(t,k,v);map.set(k,v)}
    verify(t,map);treeChecks++;
    if(i%17===0){
      let undo=t;const now=map.get(k);if(now!==undefined)undo=remove(undo,k,now);
      if(was!==undefined)undo=insert(undo,k,was);
      assert(eq(undo,before),"inverse diff differs");verify(before,old);undoChecks++;
    }
  }
  return {scope:"logical frame rollback and independent incremental Patricia model; no cryptographic hashes, DB, wire, or native timing",transitions,emptyS,nonemptyS,mixed,consumedParentEvents:rotations,branchPairs,fullyDrained,treeChecks,replacements,undoChecks};
}
console.log(JSON.stringify(run(), null, 2));
