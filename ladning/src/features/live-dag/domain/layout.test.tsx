import { describe, expect, it } from "vitest";
import { KgiProjection } from "../infrastructure/kgi-projection";
import { formatUnsigned, parseDagSnapshot, snapshotLifetime } from "./snapshot";
const a="a".repeat(64), b="b".repeat(64), c="c".repeat(64), d="d".repeat(64), outside="e".repeat(64);
const now="2026-12-13T19:00:00.000Z";
const block=(hash:string,daaScore:string,parents:string[])=>({hash,daaScore,timestampMs:"1797188400000",parents});
const sample={network:"qaspa-devnet",genesis:a,observedAt:now,countObservedAt:now,indexedBlocks:"9007199254740993",blocks:[block(d,"9007199254740994",[b,c,outside]),block(c,"9007199254740993",[a]),block(b,"9007199254740993",[a]),block(a,"0",[])]};
describe("live DAG domain",()=>{
  it("projects exact uint64 DAA, parallel groups and only actual direct parents into KGI",()=>{
    const parsed=parseDagSnapshot(sample);
    expect(formatUnsigned(parsed.indexedBlocks)).toBe("9,007,199,254,740,993");
    const projection=new KgiProjection();
    const graph=projection.project(parsed);
    expect(graph.blocks.map(b=>b.blockHash)).toEqual([a,b,c,d]);
    expect(graph.blocks[1].height).toBe(graph.blocks[2].height);
    expect(graph.blocks[1].daaScore).toBe(9007199254740993n);
    expect(graph.blocks.every(b=>b.color==="gray"&&!b.isInVirtualSelectedParentChain)).toBe(true);
    const ids=new Map(graph.blocks.map(b=>[b.id,b.blockHash]));
    expect(graph.edges.map(e=>[ids.get(e.toBlockId),ids.get(e.fromBlockId)]).sort()).toEqual([[a,b],[a,c],[b,d],[c,d]].sort());
    expect(projection.project({...parsed,blocks:[...parsed.blocks].reverse()})).toEqual(graph);
  });
  it("preserves the original sprite IDs and timeline slots across sliding snapshots",()=>{
    const parsed=parseDagSnapshot(sample);
    const projection=new KgiProjection();
    const first=projection.project(parsed);
    const second=projection.project({...parsed,blocks:parsed.blocks.filter(b=>b.hash!==a)});
    for(const b of second.blocks){
      const prior=first.blocks.find(p=>p.blockHash===b.blockHash);
      expect(b.id).toBe(prior?.id);
      expect(b.height).toBe(prior?.height);
    }
    const reset=projection.project(parseDagSnapshot({...sample,genesis:outside,blocks:[block(outside,"0",[])]}));
    expect(reset.blocks.every(b=>!first.blocks.some(p=>p.id===b.id))).toBe(true);
  });
  it("follows KGI parent height even when a child and parent have the same DAA",()=>{
    const parsed=parseDagSnapshot({...sample,blocks:[block(c,"5",[b]),block(d,"7",[a]),block(b,"5",[a]),block(a,"0",[])]});
    const graph=new KgiProjection().project(parsed);
    const byHash=new Map(graph.blocks.map(b=>[b.blockHash,b]));
    expect(byHash.get(b)!.height).toBe(byHash.get(d)!.height);
    expect(byHash.get(c)!.height).toBe(byHash.get(b)!.height+1);
    for(const edge of graph.edges)expect(edge.fromHeight).toBeGreaterThan(edge.toHeight);
  });
  it("rejects visible parent cycles rather than passing invalid geometry to KGI",()=>{
    expect(()=>parseDagSnapshot({...sample,blocks:[block(b,"5",[c]),block(c,"5",[b])]})).toThrow("Cyclic DAG snapshot");
  });
  it("bounds freshness even for a late response or a future timestamp",()=>{
    const snapshot=parseDagSnapshot(sample);
    const observed=Date.parse(now);
    expect(snapshotLifetime(snapshot,observed+14_000)).toBe(1000);
    expect(snapshotLifetime(snapshot,observed+15_000)).toBe(0);
    expect(snapshotLifetime(snapshot,observed-31_000)).toBe(0);
    expect(snapshotLifetime(snapshot,observed-1000)).toBe(15_000);
  });
  it("rejects invalid sources, duplicate blocks, missing parents and unsafe numerical formats",()=>{
    const invalid=[
      {...sample,network:"kaspa-mainnet"},
      {...sample,indexedBlocks:42},
      {...sample,indexedBlocks:"1"},
      {...sample,observedAt:"tomorrow"},
      {...sample,indexedBlocks:"18446744073709551616"},
      {...sample,blocks:[sample.blocks[0],sample.blocks[0]]},
      {...sample,blocks:[block(d,"2",[])]},
      {...sample,blocks:[block(d,"2",[d])]},
      {...sample,blocks:[block(d,"2",[a,a])]},
      {...sample,blocks:Array(65).fill(sample.blocks[0])},
      {...sample,countObservedAt:"2026-12-13T19:00:01Z"},
    ];
    for(const value of invalid)expect(()=>parseDagSnapshot(value)).toThrow();
  });
});
