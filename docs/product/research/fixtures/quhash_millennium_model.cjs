// Run: node docs/product/research/fixtures/quhash_millennium_model.cjs
// Research-only. No production consensus code.
function model() {
  "use strict";
  // Symbolic injective hash: verifies structural invariants, NOT cryptographic security or wall-clock speed.
  const assert=(p,msg)=>{if(!p)throw Error(msg)};
  const eq=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
  const sorted=x=>[...x].sort();
  const ids=new Map();
  const H=(...v)=>{const k=JSON.stringify(v);if(!ids.has(k))ids.set(k,ids.size+1);return ids.get(k)};
  const init=H("init"), link=(s,e)=>H("link",s,e[0],e[1]), root=(h,q,t)=>H("root",h,q.length,t);
  function blank(){return {h:init,t:init,q:[],m:new Map(),live:new Set()}}
  function clone(s){return {h:s.h,t:s.t,q:s.q.slice(),m:new Map(s.m),live:new Set(s.live)}}
  function count(s,x,d){const n=(s.m.get(x)||0)+d;assert(n>=0,"negative minus count");if(n)s.m.set(x,n);else s.m.delete(x)}
  function append(s,e){s.q.push(e);s.t=link(s.t,e);if(!e[0])count(s,e[1],1)}
  function edit(s,x,plus,k=6,shortcut=false){
    assert(s.live.has(x)!==plus,"illegal edit");
    if(plus)s.live.add(x);else s.live.delete(x);
    let calls=1;append(s,[plus,x]);
    if(!plus){const n=Math.min(k,s.q.length);for(let i=0;i<n;i++){
      const e=s.q.shift();s.h=link(s.h,e);calls++;
      if(!e[0])count(s,e[1],-1);
      else if(shortcut?s.live.has(e[1]):!s.m.has(e[1])){append(s,e);calls++;}
    }}
    return calls+1;
  }
  function restore(h,q,c){
    const s={h,t:h,q:[],m:new Map(),live:new Set()}, last=new Map();
    for(const e of q){if(typeof e[0]!=="boolean"||last.get(e[1])===e[0])return null;
      last.set(e[1],e[0]);append(s,e);if(e[0])s.live.add(e[1]);else s.live.delete(e[1]);}
    return root(s.h,s.q,s.t)===c?s:null;
  }
  const commit=s=>root(s.h,s.q,s.t);
  function audit(s,k=6){
    const a=restore(s.h,s.q,commit(s));assert(a,"opening rejected");
    assert(eq(sorted(a.live),sorted(s.live)),"set mismatch");
    assert(eq([...a.m].sort(),[...s.m].sort()),"minus count mismatch");
    assert(a.t===s.t,"tail mismatch");
    if(k===6)assert(s.q.length<=2*s.live.size,"6-step bound");
    if(k===7)assert(s.q.length<=(3-Math.sqrt(2))*s.live.size+1e-8,"7-step bound");
    return a;
  }
  let exhaustive=0, reinserts=0, maxHashes=0, maxRatio=0;
  function visit(s,depth,seen){
    audit(s);
    if(!depth)return;
    for(const x of ["a","b","c"]){
      const a=clone(s),plus=!a.live.has(x),next=new Set(seen);
      if(plus&&next.has(x))reinserts++;if(plus)next.add(x);
      const h=edit(a,x,plus);assert(h<=(plus?2:14),"hash budget");
      maxHashes=Math.max(maxHashes,h);exhaustive++;
      if(a.live.size)maxRatio=Math.max(maxRatio,a.q.length/a.live.size);
      visit(a,depth-1,next);
    }
  }
  visit(blank(),10,new Set());
  // Exercise the sharp 14-hash deletion case from the paper.
  const seven=blank();for(let i=0;i<7;i++)edit(seven,String(i),true);
  assert(edit(seven,"6",false)===14,"tight hash budget");audit(seven);
  // Find a reachable case where testing only current membership fails after reinsertion.
  // Compare with the paper's generic minus-count algorithm, not a claimed chain exploit.
  let witness=null;
  function seek(a,b,trace,d){
    if(witness||!d)return;
    for(const x of ["a","b","c","d","e","f","g"]){
      const plus=!a.live.has(x),aa=clone(a),bb=clone(b);
      edit(aa,x,plus);edit(bb,x,plus,6,true);
      if(!restore(bb.h,bb.q,commit(bb)) || !eq(aa.q,bb.q)){
        witness={trace:[...trace,(plus?"+":"-")+x],correct:aa.q,shortcut:bb.q};
        return;
      }
      // Search only deterministic prefix variants in the bounded fixture below.
      if(trace.length>=7)seek(aa,bb,[...trace,(plus?"+":"-")+x],d-1);
      if(witness)return;
    }
  }
  const a0=blank(),b0=blank(),prefix=[];
  for(const x of ["a","b","c","d","e","f","g","h","i","j","k","l"]){
    edit(a0,x,true);edit(b0,x,true,6,true);prefix.push("+"+x);
  }
  // Delete near the tail, then reinsert before its obsolete plus reaches the head.
  for(const [x,plus] of [["l",false],["l",true]]){
    edit(a0,x,plus);edit(b0,x,plus,6,true);prefix.push((plus?"+":"-")+x);
  }
  seek(a0,b0,prefix,4);
  assert(witness,"expected reinsertion shortcut counterexample");
  // Canonical compressed binary Patricia over 288-bit outpoints; symbolic hashes.
  const key=i=>i.toString(2).padStart(288,"0");
  function trie(records){
    const rows=[...records].sort((a,b)=>a[0].localeCompare(b[0]));
    function node(rs,lo,hi){
      if(hi-lo===1)return H("leaf",rs[lo][0],...rs[lo][1]);
      const a=rs[lo][0],b=rs[hi-1][0];let bit=0;
      while(a[bit]===b[bit])bit++;
      assert(bit<288,"duplicate outpoint");
      let mid=lo+1;while(mid<hi&&rs[mid][0][bit]==="0")mid++;
      assert(mid<hi,"invalid partition");
      return H("branch",bit,node(rs,lo,mid),node(rs,mid,hi));
    }
    return H("troot",rows.length,rows.length?node(rows,0,rows.length):H("tempty"));
  }
  const records=Array.from({length:8},(_,i)=>[key(i),[1000+i,10+i,false,1,"script"+i]]);
  const expected=trie(records);let permutations=0;
  function perm(a,rest){if(!rest.length){assert(trie(a)===expected,"not canonical");permutations++;return}
    for(let i=0;i<rest.length;i++)perm([...a,rest[i]],rest.filter((_,j)=>j!==i))}
  perm([],records);
  const changed=records.map(([k,v],i)=>[k,i===3?[v[0],v[1]+1,...v.slice(2)]:v]);
  assert(trie(changed)!==expected,"DAA metadata not committed");
  assert(trie(records.slice(1))!==expected,"missing record");
  const q1=blank(),q2=blank();for(const x of ["a","b"])edit(q1,x,true);for(const x of ["b","a"])edit(q2,x,true);
  assert(commit(q1)!==commit(q2)&&eq(sorted(q1.live),sorted(q2.live)),"history dependence");
  const q3=blank();edit(q3,"a",true);edit(q3,"a",false);
  assert(q3.q.length===0&&commit(q3)!==commit(blank()),"empty history dependence");
  let seed=0x51415350;const rnd=n=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed%n};
  const stats=[];
  for(const k of [6,7,8]){
    const s=blank();let peak=0,hashes=0,checks=0,restart=0,tamper=0;
    for(let i=0;i<128;i++)edit(s,String(i),true,k);
    for(let i=0;i<20000;i++){
      const x=String(rnd(251));const plus=!s.live.has(x);
      hashes+=edit(s,x,plus,k);if(s.live.size)peak=Math.max(peak,s.q.length/s.live.size);
      const c=(k-1-Math.sqrt((k-3)**2-8))/2;
      assert(s.q.length<=c*s.live.size+1e-8,"general bound");checks++;
      if(i%97===0){
        const a=audit(s,k), b=clone(s);
        const y=String(rnd(251)), add=!b.live.has(y);
        edit(a,y,add,k);edit(b,y,add,k);assert(commit(a)===commit(b),"restart continuation");restart++;
        if(s.q.length){const bad=s.q.slice();bad[0]=[!bad[0][0],bad[0][1]];assert(!restore(s.h,bad,commit(s)),"tamper accepted");tamper++;}
      }
    }
    // Drain to empty, preserving the invariant after each spend.
    for(const x of [...s.live]){edit(s,x,false,k);audit(s,k)}
    assert(!s.q.length,"nonempty drained queue");
    stats.push({budget:k,checks,peak:Number(peak.toFixed(6)),hashes,restart,tamper});
  }
  // Deliberately tiny 4-bit function to validate the reduction's extraction logic.
  // This is not a real cryptographic hash and no real security parameter is attacked.
  const tiny=v=>{let s=2166136261;for(const ch of JSON.stringify(v))s=Math.imul(s^ch.charCodeAt(0),16777619);return s>>>28};
  const tinypath=o=>{let p=[o.h];for(const e of o.q)p.push(tiny(["link",p[p.length-1],e]));return p};
  const tinyroot=o=>["root",o.h,o.q.length,tinypath(o).at(-1)];
  function extract(a,b){
    const ra=tinyroot(a),rb=tinyroot(b);assert(tiny(ra)===tiny(rb),"not a collision");
    if(!eq(ra,rb))return [ra,rb,"root"];
    const ap=tinypath(a),bp=tinypath(b);
    for(let j=a.q.length-1;j>=0;j--){
      const x=["link",ap[j],a.q[j]],y=["link",bp[j],b.q[j]];
      if(!eq(x,y))return [x,y,"link"];
    }
    throw Error("distinct openings did not extract");
  }
  const buckets=new Map();let collisions=0,rootExtract=0,linkExtract=0;
  for(let h=0;h<16;h++)for(const q of [[],[[true,0]],[[true,1]],[[false,0]],[[true,0],[false,0]],[[true,0],[true,1]],[[false,0],[true,0]]]){
    const o={h,q},d=tiny(tinyroot(o));
    for(const a of buckets.get(d)||[]){const [x,y,where]=extract(a,o);
      assert(!eq(x,y)&&tiny(x)===tiny(y),"invalid extracted collision");
      collisions++;if(where==="root")rootExtract++;else linkExtract++;}
    if(!buckets.has(d))buckets.set(d,[]);buckets.get(d).push(o);
  }
  assert(rootExtract&&linkExtract,"both extraction branches");
  return {scope:"symbolic structural model plus deliberately tiny hash reduction; not native performance, proof kernel, or cryptographic assurance",exhaustive,reinserts,maxHashes,tightDeleteHashes:14,maxRatio,permutations,stats,witness,collisions,rootExtract,linkExtract};
}
console.log(JSON.stringify(model(), null, 2));
