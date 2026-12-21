import {describe,it,expect} from "vitest";
import {LiveBlocks} from "../../../../shared/live-ui/domain/live-blocks";
import type {DagSnapshot,DagBlock} from "../../../../shared/live-ui/domain/snapshot";
const hash=(n:number)=>n.toString(16).padStart(64,"0");
const genesis=hash(1),session="a".repeat(32);
const block=(n:number,parent:number):DagBlock=>({hash:hash(n),daaScore:String(n),timestampMs:"1",parents:[hash(parent)]});
const base:DagSnapshot={network:"qaspa-devnet",genesis,observedAt:"2026-12-13T00:00:00Z",countObservedAt:"2026-12-13T00:00:00Z",indexedBlocks:"2",blocks:[block(2,1),{hash:genesis,daaScore:"0",timestampMs:"0",parents:[]}]};
const event=(b:DagBlock,g=genesis,s=session)=>({block_hash:b.hash,dag:{...b,genesis:g,session:s}});
describe("node-observed graph",()=>{
 it("renders before REST and preserves indexed facts through stale snapshots, then deduplicates",()=>{
  const live=new LiveBlocks();live.reconcile(base,0);
  expect(live.observe(event(block(3,2)),1)).toBe(true);
  expect(live.graph(2)?.blocks.map(b=>b.hash)).toContain(hash(3));
  expect(live.indexed?.indexedBlocks).toBe("2");
  expect(live.observe(event(block(3,2)),3)).toBe(false);
  expect(live.reconcile(base,4).blocks.map(b=>b.hash)).toContain(hash(3));
  expect(live.reconcile({...base,indexedBlocks:"3",blocks:[block(3,2),...base.blocks]},5).blocks.filter(b=>b.hash===hash(3))).toHaveLength(1);
 });
 it("retains verified node block details while the index catches up",()=>{
  const live=new LiveBlocks();live.reconcile(base,0);
  expect(live.observe({...event(block(3,2)),blueScore:"9007199254740993",txCount:7},1)).toBe(true);
  expect(live.graph(2)?.blocks.find(b=>b.hash===hash(3))).toMatchObject({blueScore:"9007199254740993",txCount:7});
  expect(live.reconcile({...base,indexedBlocks:"3",blocks:[block(3,2),...base.blocks]},3).blocks.find(b=>b.hash===hash(3))).toMatchObject({blueScore:"9007199254740993",txCount:7});
 });
 it("rejects other chains, malformed headers and cycles; clears unindexed data on source change",()=>{
  const live=new LiveBlocks();live.reconcile(base,0);
  expect(live.observe(event(block(3,2),hash(9)),1)).toBe(false);
  expect(live.observe(event({...block(3,2),parents:[hash(3)]}),1)).toBe(false);
  expect(live.observe(event(block(3,4)),1)).toBe(true);
  expect(live.observe(event(block(4,3)),2)).toBe(false);
  expect(live.observe(event(block(5,2),genesis,"b".repeat(32)),3)).toBe(true);
  expect(live.graph(4)?.blocks.map(b=>b.hash)).not.toContain(hash(3));
  live.resetStream();expect(live.graph(5)?.blocks).toHaveLength(2);
 });
 it("keeps the newest DAG ranks when a delayed lower-ranked header arrives",()=>{
  const live=new LiveBlocks();live.reconcile(base,0);
  for(let n=100;n<164;n++)live.observe(event(block(n,n-1)),1);
  const before=live.graph(2)?.blocks.map(b=>b.hash);
  expect(before).toHaveLength(64);
  expect(live.observe(event(block(99,2)),3)).toBe(false);
  expect(live.graph(4)?.blocks.map(b=>b.hash)).toEqual(before);
  expect(live.observe(event(block(164,163)),5)).toBe(true);
  const after=live.graph(6)?.blocks.map(b=>b.hash);
  expect(after).toContain(hash(164));
  expect(after).not.toContain(hash(100));
  expect(after).toHaveLength(64);
 });
 it("expires a missing index commit and bounds the display window",()=>{
  const live=new LiveBlocks();live.reconcile(base,0);
  for(let n=3;n<90;n++)live.observe(event(block(n,n-1)),n);
  expect(live.graph(90)?.blocks).toHaveLength(64);
  expect(live.graph(31_000)?.blocks).toHaveLength(2);
 });
});
