// Test data only. Never imported by the production landing.
export const hash = n => n.toString(16).padStart(64,"0");
export function dagFixture(step = 0) {
  const observedAt = new Date().toISOString();
  const blocks = [
    {hash:hash(1),daaScore:"0",parents:[]},
    {hash:hash(2),daaScore:"1",parents:[hash(1)]},
    {hash:hash(3),daaScore:"1",parents:[hash(1)]},
    {hash:hash(4),daaScore:"2",parents:[hash(2),hash(3),hash(99)]},
  ];
  if(step>0)blocks.push({hash:hash(5),daaScore:"3",parents:[hash(4)]});
  return {network:"qaspa-devnet",genesis:hash(1),observedAt,countObservedAt:observedAt,
    indexedBlocks:String(1512200+step),blocks:blocks.map(b=>({...b,timestampMs:String(Date.now()-1000)}))};
}
