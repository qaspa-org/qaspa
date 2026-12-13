import { describe, expect, it } from "vitest";
import { layoutDag, centeredIndex } from "./layout";
import { formatUnsigned, parseDagSnapshot, snapshotLifetime } from "./snapshot";
const a="a".repeat(64), b="b".repeat(64), c="c".repeat(64), d="d".repeat(64), outside="e".repeat(64);
const now="2026-12-13T19:00:00.000Z";
const block=(hash:string,daaScore:string,parents:string[])=>({hash,daaScore,timestampMs:"1797188400000",parents});
const sample={network:"qaspa-devnet",genesis:a,observedAt:now,countObservedAt:now,indexedBlocks:"9007199254740993",blocks:[block(d,"9007199254740994",[b,c,outside]),block(c,"9007199254740993",[a]),block(b,"9007199254740993",[a]),block(a,"0",[])]};
describe("live DAG domain",()=>{
  it("keeps exact uint64 values, including scores above JavaScript safe integers",()=>{
    const parsed=parseDagSnapshot(sample);
    expect(formatUnsigned(parsed.indexedBlocks)).toBe("9,007,199,254,740,993");
    const layout=layoutDag(parsed.blocks);
    expect(layout.points.map(p=>p.block.hash)).toEqual([a,b,c,d]);
    expect(layout.points[1].x).toBe(layout.points[2].x);
    expect(layout.points[1].y).toBe(-layout.points[2].y);
    expect(layout.points[3].x).toBeGreaterThan(layout.points[2].x);
    expect(layout.edges.map(e=>[e.from.block.hash,e.to.block.hash]).sort()).toEqual([[a,b],[a,c],[b,d],[c,d]].sort());
    expect(layoutDag([...parsed.blocks].reverse())).toEqual(layout);
  });
  it("uses centered KGI rows for odd and even parallel groups",()=>{
    for(const size of [1,2,3,4,5,64]){
      const ys=Array.from({length:size},(_,i)=>centeredIndex(i,size));
      expect(new Set(ys).size).toBe(size);
      expect(Math.min(...ys) + Math.max(...ys)).toBe(0);
    }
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
