// Deterministic browser QA only; never imported by the production landing.
export const hash = n => n.toString(16).padStart(64,"0");
const timestamp = Date.now() - 60_000;
export function dagFixture(step = 0) {
  const observedAt = new Date().toISOString();
  const blocks = [{hash:hash(1),daaScore:"0",parents:[],timestampMs:String(timestamp)}];
  let tips = [hash(1)], nextId=2;
  for(let h=1;h<=24+step;h++){
    const count=h%4===1?2:1;
    const children=[];
    for(let i=0;i<count;i++){
      const id=hash(nextId++);
      blocks.push({hash:id,daaScore:String(h),parents:[...tips],timestampMs:String(timestamp+h*100)});
      children.push(id);
    }
    tips=children;
  }
  return {network:"qaspa-devnet",genesis:hash(1),observedAt,countObservedAt:observedAt,
    indexedBlocks:String(1512200+step),blocks};
}
