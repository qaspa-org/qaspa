import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import { chromium } from "playwright-core";
import { startServer } from "./serve-export.mjs";
import { dagFixture, hash } from "./dag-fixture.mjs";

const live = process.env.LIVE_DAG_API;
if (live && !/^http:\/\/127\.0\.0\.1:\d+$/.test(live)) throw new Error("Live qualification requires the local disposable API");
const output = new URL("../visual-qa/", import.meta.url);
await mkdir(output,{recursive:true});
let step=0, outage=false, requests=0, inFlight=0, maxInFlight=0;
let lastSnapshot=null;
const {url,close}=await startServer({dagSource:async()=>{
  requests++; inFlight++; maxInFlight=Math.max(maxInFlight,inFlight);
  try {
    if(outage) return {status:503,body:{status:"unavailable"}};
    if(!live){lastSnapshot=dagFixture(step);return {status:200,body:lastSnapshot};}
    const r=await fetch(live+"/api/landing-dag",{signal:AbortSignal.timeout(10_000)});
    const body=await r.json();
    if(r.ok)lastSnapshot=body;
    return {status:r.status,body};
  }finally{inFlight--;}
}});
let browser;
const evidence=[];
try {
  browser=await chromium.launch({headless:true,args:["--use-gl=angle","--use-angle=swiftshader","--enable-unsafe-swiftshader"]});
  const profiles=live?[["real-devnet",{width:1440,height:1000}]]:[["desktop",{width:1440,height:1000}],["mobile",{width:390,height:844}]];
  for(const [name,viewport] of profiles){
    step=0;outage=false;
    const context=await browser.newContext({viewport,deviceScaleFactor:1,reducedMotion:"reduce",isMobile:name==="mobile",hasTouch:name==="mobile"});
    const page=await context.newPage();
    const errors=[];
    page.on("pageerror",error=>errors.push(error.message));
    await page.goto(url,{waitUntil:"domcontentloaded"});
    const section=page.locator("#live-blockdag");
    const status=section.locator(".qaspa-dag__card .qaspa-dag__status");
    const count=section.getByTestId("dag-count");
    await section.scrollIntoViewIfNeeded();
    await status.and(page.locator('[data-status="live"]')).waitFor({timeout:30_000});
    const readGraph=async()=>page.evaluate(()=>({
      hashes:[...document.querySelectorAll("[data-block-hash]")].map(x=>x.getAttribute("data-block-hash")).sort(),
      edges:[...document.querySelectorAll("[data-parent][data-child]")].map(x=>x.getAttribute("data-parent")+":"+x.getAttribute("data-child")).sort()
    }));
    async function verifyGraph(){
      // Read exactly the response whose hashes are present in the DOM, not a racing fresh snapshot.
      const expected=lastSnapshot;
      assert(expected);
      const graph=await readGraph();
      const set=new Set(expected.blocks.map(b=>b.hash));
      assert.deepEqual(graph.hashes,[...set].sort());
      assert.deepEqual(graph.edges,expected.blocks.flatMap(b=>b.parents.filter(p=>set.has(p)).map(p=>p+":"+b.hash)).sort());
      assert.equal(await count.innerText(),expected.indexedBlocks.replace(/\B(?=(\d{3})+(?!\d))/g,","));
      return graph;
    }
    // No miner advances until the first snapshot is independently verified.
    const initial=await verifyGraph();
    const initialCount=BigInt(lastSnapshot.indexedBlocks);
    const expand=section.getByRole("button",{name:"Expand live BlockDAG"});
    await expand.click();
    const dialog=page.getByRole("dialog",{name:"Live BlockDAG explorer"});
    await dialog.waitFor();
    assert.equal(await page.getByTestId("dag-graph").count(),1);
    assert.deepEqual(await readGraph(),initial);
    const before=await dialog.getByTestId("dag-graph").getAttribute("viewBox");
    await dialog.getByRole("button",{name:"Zoom in",exact:true}).click();
    assert.notEqual(await dialog.getByTestId("dag-graph").getAttribute("viewBox"),before);
    await dialog.getByRole("button",{name:"Pan left",exact:true}).click();
    await dialog.getByRole("button",{name:"Back to latest"}).click();
    assert.equal(await dialog.getByTestId("dag-graph").getAttribute("viewBox"),before);
    const last=lastSnapshot.blocks.reduce((a,b)=>BigInt(a.daaScore)>BigInt(b.daaScore)?a:b);
    await dialog.getByRole("button",{name:"Inspect block "+last.hash,exact:true}).focus();
    await page.keyboard.press("Enter");
    assert.match(await dialog.getByTestId("dag-details").innerText(),new RegExp(last.hash));
    await page.screenshot({path:new URL(name+"-dag-expanded.png",output).pathname,animations:"disabled"});
    await page.keyboard.press("Escape");
    await dialog.waitFor({state:"hidden"});
    await page.waitForFunction(()=>document.activeElement?.getAttribute("aria-label")==="Expand live BlockDAG");
    await section.screenshot({path:new URL(name+"-dag-preview.png",output).pathname,animations:"disabled"});
    if(live){
      assert(process.env.LIVE_DAG_START_MINING);
      await writeFile(process.env.LIVE_DAG_START_MINING,"ready\n");
    }else step=1;
    await page.waitForFunction(old=>[...document.querySelectorAll("[data-block-hash]")].some(n=>!old.includes(n.getAttribute("data-block-hash"))),initial.hashes,{timeout:90_000});
    await page.waitForFunction(old=>BigInt(document.querySelector('[data-testid="dag-count"]').textContent.replaceAll(",",""))>BigInt(old),String(initialCount),{timeout:100_000});
    if(!live){const next=await verifyGraph();assert(next.hashes.includes(hash(5)));}
    const retained=await readGraph();
    outage=true;
    await status.and(page.locator('[data-status="delayed"]')).waitFor({timeout:30_000});
    // Old data is visibly delayed, not erased or silently labeled live.
    assert.deepEqual(await readGraph(),retained);
    outage=false;
    await status.and(page.locator('[data-status="live"]')).waitFor({timeout:40_000});
    if(!live)await verifyGraph();
    const dim=await page.evaluate(()=>({width:innerWidth,doc:document.documentElement.scrollWidth}));
    assert(dim.doc<=dim.width+1,JSON.stringify(dim));
    assert.deepEqual(errors,[]);
    await context.close();
    evidence.push({profile:name,initialBlocks:initial.hashes.length,initialEdges:initial.edges.length,initialCount:String(initialCount),source:live?"real loopback DevNet API":"deterministic test fixture"});
    console.log("DAG browser PASS",name,evidence.at(-1));
  }
  assert.equal(maxInFlight,1,"one non-overlapping data source per active page");
  await writeFile(new URL(live?"dag-live-result.json":"dag-result.json",output),JSON.stringify({result:"PASS",evidence,requests,maxInFlight},null,2));
} finally {
  await browser?.close();
  await close();
}
