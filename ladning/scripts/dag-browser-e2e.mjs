import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { evidenceDirectory } from "./evidence-dir.mjs";
import { chromium } from "playwright-core";
import { closeBrowserFixture } from "./browser-cleanup.mjs";
import { startServer } from "./serve-export.mjs";
import { dagFixture } from "./dag-fixture.mjs";

const live = process.env.LIVE_DAG_API;
const explorerDag = process.env.NEXT_PUBLIC_EXPLORER_URL
  ? new URL("/dag/", process.env.NEXT_PUBLIC_EXPLORER_URL).href
  : null;
if (live && explorerDag) throw new Error("Live local DAG qualification requires the local DAG build");
if (live && (!/^http:\/\/127\.0\.0\.1:\d+$/.test(live)||!/^http:\/\/127\.0\.0\.1:\d+$/.test(process.env.LIVE_DAG_SOCKET??""))) throw new Error("Live qualification requires the local disposable API and Socket.IO server");
const output = await evidenceDirectory(live?"dag-live":"dag-fixture");
let step=0, outage=false, invalid=false, missingSupply=false, requests=0, inFlight=0, maxInFlight=0;
let measureSinglePage=false, firstStepOneRequest=0;
const observed=[];
function observe(snapshot){observed.push(snapshot);if(observed.length>24)observed.shift();}
const {url,close,wake,joinedCount,socketEvents,observedHeaders}=await startServer({liveSocket:process.env.LIVE_DAG_SOCKET,dagSource:async()=>{
  requests++; inFlight++;
  if(step===1 && !firstStepOneRequest) firstStepOneRequest=Date.now();
  if(measureSinglePage)maxInFlight=Math.max(maxInFlight,inFlight);
  try {
    if(outage) return {status:503,body:{status:"unavailable"}};
    if(invalid) return {status:200,body:{network:"wrong-network"}};
    if(!live){const body=dagFixture(step);if(missingSupply)delete body.indexedSupplySompi;observe(body);return {status:200,body};}
    const r=await fetch(live+"/api/landing-dag",{signal:AbortSignal.timeout(10_000)});
    const body=await r.json();
    if(r.ok)observe(body);
    return {status:r.status,body};
  }finally{inFlight--;}
}});
const canvasSelector='canvas[data-engine="kaspa-graph-inspector"][data-rendered-graph]';
const statusSelector='.qaspa-dag__status';
const status=(page,value)=>page.locator(statusSelector+'[data-status="'+value+'"]');
const evidence=[];
const observeErrors=(page,errors)=>{
  page.on("pageerror",error=>errors.push(error.message));
  page.on("request",request=>{
    if(/^https?:/.test(request.url())&&!request.url().startsWith(url+"/"))
      errors.push("External request: "+request.url());
  });
};

async function readGraph(page){
  return page.evaluate(selector=>{
    const canvas=document.querySelector(selector);
    const count=document.querySelector('[data-testid="dag-count"]');
    return canvas?.dataset.renderedGraph
      ? {...JSON.parse(canvas.dataset.renderedGraph), count:count?.getAttribute("data-value")??null, engine:canvas.dataset.engine}
      : null;
  },canvasSelector);
}
// Independent test oracle: use only REST facts and recorded node headers,
// never the renderer's own set as the source of the expected block window.
function rankBlocks(a,b){
  const x=BigInt(a.daaScore),y=BigInt(b.daaScore);
  return x===y?(a.hash<b.hash?1:a.hash>b.hash?-1:0):x>y?-1:1;
}
function extendWindow(blocks,header){
  if(blocks.some(block=>block.hash===header.hash))return blocks;
  return [...blocks,header].sort(rankBlocks).slice(0,64);
}
function matchesGraph(graph,snapshot,blocks=snapshot.blocks){
  if(!graph)return false;
  const hashes=new Set(blocks.map(b=>b.hash));
  const edges=blocks.flatMap(b=>b.parents.filter(p=>hashes.has(p)).map(p=>p+":"+b.hash)).sort();
  return JSON.stringify(graph.hashes)===JSON.stringify([...hashes].sort()) &&
    JSON.stringify(graph.edges)===JSON.stringify(edges) &&
    (graph.count===null||graph.count===snapshot.indexedBlocks.replace(/\B(?=(\d{3})+(?!\d))/g,","));
}
function matchesLiveWindow(graph){
  const active=observedHeaders().filter(h=>h.receivedAt>performance.now()-30_000);
  // A frame may precede the latest received event. Check exact windows
  // at delivered prefixes, but never drop an arbitrary indexed/live block.
  const checked=new Set();
  for(const snapshot of [...observed].reverse()){
    if(graph.count!==null&&graph.count!==snapshot.indexedBlocks.replace(/\B(?=(\d{3})+(?!\d))/g,","))continue;
    const key=JSON.stringify([snapshot.genesis,snapshot.indexedBlocks,snapshot.blocks]);
    if(checked.has(key))continue;
    checked.add(key);
    const sessions=new Map();
    for(const header of active){
      if(header.genesis!==snapshot.genesis)continue;
      if(!sessions.has(header.session))sessions.set(header.session,[]);
      sessions.get(header.session).push(header);
    }
    for(const headers of sessions.values()){
      let window=[...snapshot.blocks].sort(rankBlocks);
      for(const header of headers){
        window=extendWindow(window,header);
        if(matchesGraph(graph,snapshot,window))return true;
      }
    }
  }
  return false;
}
async function verifyGraph(page){
  await page.locator(canvasSelector).waitFor({timeout:45_000});
  for(let attempt=0;attempt<40;attempt++){
    const graph=await readGraph(page);
    if(graph){
      if(observed.some(snapshot=>matchesGraph(graph,snapshot))||(live&&matchesLiveWindow(graph))){
        assert.equal(graph.engine,"kaspa-graph-inspector");
        return graph;
      }
    }
    await page.waitForTimeout(100);
  }
  throw new Error("Actual KGI sprite census/count did not match a source response");
}
async function settled(page){
  await page.waitForFunction(selector=>{
    const c=document.querySelector(selector);
    if(!c||c.dataset.animating!=="false"||!c.dataset.visibleBlocks)return false;
    return JSON.parse(c.dataset.visibleBlocks).length>0;
  },canvasSelector,{timeout:30_000});
}
let browser;
try {
  browser=await chromium.launch({headless:true,args:["--use-gl=angle","--use-angle=swiftshader","--enable-unsafe-swiftshader"]});
  const profiles=live?[["real-devnet",{width:1440,height:1000}]]:[["desktop",{width:1440,height:1000}],["mobile",{width:390,height:844}]];
  for(const [name,viewport] of profiles){
    let phase="preview";
    const watchdog=setTimeout(()=>{
      console.error(`KGI browser ${name} timed out during ${phase}`);
      process.exit(1);
    },live?300_000:240_000);
    watchdog.unref();
    step=0;outage=false;invalid=false;missingSupply=false;measureSinglePage=false;firstStepOneRequest=0;
    const context=await browser.newContext({viewport,deviceScaleFactor:1,colorScheme:"dark",reducedMotion:"no-preference",isMobile:name==="mobile",hasTouch:name==="mobile"});
    const preview=await context.newPage();
    const errors=[];
    observeErrors(preview,errors);
    await preview.goto(url,{waitUntil:"domcontentloaded"});
    const section=preview.locator("#live-blockdag");
    await section.scrollIntoViewIfNeeded();
    await status(preview,"live").waitFor({timeout:30_000});
    const initialPreview=await verifyGraph(preview);
    if(name==="mobile"){
      const canvas=preview.locator(canvasSelector);
      await canvas.evaluate(el=>el.scrollIntoView({block:"center",behavior:"instant"}));
      await preview.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
      assert.equal(await canvas.evaluate(el=>getComputedStyle(el).pointerEvents),explorerDag ? "auto" : "none");
      assert.equal(await canvas.evaluate(el=>getComputedStyle(el).touchAction),"pan-y");
      const bounds=await canvas.boundingBox();
      assert(bounds&&bounds.height>100);
      const x=bounds.x+bounds.width*.35;
      const y=Math.min(viewport.height-35,bounds.y+bounds.height*.65);
      assert(y>150&&y<viewport.height&&y>bounds.y,"swipe begins inside the visible graph preview");
      assert(await preview.evaluate(({x,y})=>!!document.elementFromPoint(x,y)?.closest(".qaspa-dag__preview"),{x,y}),
        "swipe hits the preview, not a header or overlay");
      const beforeScroll=await preview.evaluate(()=>window.scrollY);
      const cdp=await context.newCDPSession(preview);
      try{
        await cdp.send("Input.dispatchTouchEvent",{type:"touchStart",touchPoints:[{x,y}]});
        for(let i=1;i<=8;i++){
          await cdp.send("Input.dispatchTouchEvent",{type:"touchMove",touchPoints:[{x,y:y-i*16}]});
          await preview.waitForTimeout(30);
        }
        await cdp.send("Input.dispatchTouchEvent",{type:"touchEnd",touchPoints:[]});
        await preview.waitForFunction(old=>window.scrollY>old+10,beforeScroll,{timeout:5000});
      }finally{await cdp.detach();}
      await section.scrollIntoViewIfNeeded();
    }
    for (const id of ["dag-count","dag-hashrate","dag-supply","dag-bps"]) await preview.getByTestId(id).waitFor({state:"visible"});
    if (!live) {
      assert.equal(await preview.getByTestId("dag-hashrate").getAttribute("data-value"),"1.25 TH/s");
      assert.equal(await preview.getByTestId("dag-supply").getAttribute("data-value"),"1,234,567.89012345");
      assert.equal(await preview.getByTestId("dag-bps").getAttribute("data-value"),"9.50");
    }
    if (!live) {
      const activity=preview.getByTestId("latest-transactions");
      assert.equal(await activity.locator("tbody tr").count(),1);
      assert.match(await activity.innerText(),/1\.23456789 QASPA/);
      await activity.locator("tbody tr").first().waitFor();
      const first=await activity.locator("tbody tr").first().getAttribute("data-transaction-id");
      for(let i=0;i<100&&!joinedCount();i++)await preview.waitForTimeout(30);
      assert(joinedCount()>0,"fixture socket joined blocks room");
      // Keep REST frozen: verified node headers must render without changing indexed facts.
      const nextFixture=dagFixture(1),newBlock=nextFixture.blocks.at(-1);
      wake(newBlock.hash,{...newBlock,genesis:"f".repeat(64),session:"a".repeat(32)});
      await preview.waitForTimeout(150);
      assert(!(await readGraph(preview)).hashes.includes(newBlock.hash),"wrong genesis ignored");
      wake(newBlock.hash,{...newBlock,genesis:nextFixture.genesis,session:"a".repeat(32)});
      await preview.waitForFunction(({s,h})=>{
        const visible=document.querySelector(s)?.dataset.visibleBlocks;
        return visible&&JSON.parse(visible).some(block=>block.hash===h);
      },{s:canvasSelector,h:newBlock.hash},{timeout:20_000});
      const heldSnapshot=dagFixture(0);
      assert(matchesGraph(await readGraph(preview),heldSnapshot,extendWindow(heldSnapshot.blocks,newBlock)),
        "all expected indexed blocks and the new node header are present before REST changes");

      assert.equal(await preview.getByTestId("dag-count").getAttribute("data-value"),initialPreview.count,"node header did not change indexed count");
      assert.equal(await preview.getByTestId("dag-supply").getAttribute("data-value"),"1,234,567.89012345");
      step=1; wake(newBlock.hash);
      await preview.waitForFunction(old=>document.querySelector('[data-testid="latest-transactions"] tbody tr')?.getAttribute("data-transaction-id")!==old,first,{timeout:20_000});
      assert.equal(await activity.locator("tbody tr").count(),2);
      assert.equal(await preview.getByTestId("dag-count").getAttribute("data-value"),"1,512,201");
      assert.equal(await preview.getByTestId("dag-supply").getAttribute("data-value"),"1,234,568.89012345");
      assert.equal(await preview.getByTestId("dag-supply").locator(".qaspa-roll").getAttribute("data-direction"),"up");
      missingSupply=true; wake("a".repeat(64));
      await preview.getByText("Updating",{exact:true}).waitFor({timeout:20_000});
      assert.equal(await preview.getByTestId("dag-supply").getAttribute("data-value"),"1,234,568.89012345");
      missingSupply=false;
      step=0;wake("b".repeat(64));
      await preview.waitForFunction(old=>!!document.querySelector(`[data-testid="latest-transactions"] tbody tr[data-transaction-id="${old}"]`),first,{timeout:20_000});
      await preview.waitForFunction(old=>document.querySelector('[data-testid="dag-count"]')?.getAttribute("data-value")===old,initialPreview.count,{timeout:20_000});
      await verifyGraph(preview);
    }
    await settled(preview);
    await section.screenshot({path:new URL(name+"-kgi-preview.png",output).pathname,animations:"disabled",timeout:30_000});
    const link=section.getByRole("link",{name:"Explore BlockDAG"});
    assert.equal(await link.getAttribute("href"),explorerDag ?? "/dag/");
    assert.equal(await link.getAttribute("target"),"_blank");
    if (explorerDag) {
      // Intercept the external origin so PR QA never leaves the loopback fixture.
      await context.route(explorerDag, route => route.fulfill({status:200,contentType:"text/html",body:"<h1>Explorer fixture</h1>"}));
      const opened=preview.waitForEvent("popup",{timeout:30_000});
      await link.click();
      const explorer=await opened;
      await explorer.waitForURL(explorerDag);
      assert.equal(await explorer.locator("h1").innerText(),"Explorer fixture");
      const redirect=await context.newPage();
      await redirect.goto(url+"/dag/",{waitUntil:"domcontentloaded"});
      await redirect.waitForURL(explorerDag);
      assert.equal(await redirect.locator("h1").innerText(),"Explorer fixture");
      assert.deepEqual(errors,[]);
      await context.close();
      clearTimeout(watchdog);
      evidence.push({profile:name,engine:initialPreview.engine,source:"deterministic test fixture",explorerRedirect:true});
      console.log("KGI production browser PASS",name,evidence.at(-1));
      continue;
    }
    const opened=preview.waitForEvent("popup",{timeout:30_000});
    await link.click();
    const page=await opened;
    observeErrors(page,errors);
    await page.waitForURL("**/dag/");
    await page.waitForLoadState("domcontentloaded");
    await preview.close();
    await page.waitForFunction(()=>document.visibilityState==="visible");
    await status(page,"live").waitFor({timeout:30_000});
    const initial=await verifyGraph(page);
    assert.deepEqual({...initial,count:initialPreview.count},initialPreview,"both documents use the same KGI snapshot while mining is paused");
    assert.equal(await page.locator(".qaspa-dag__metrics").count(),0,"fullscreen contains no metrics");
    const canvasBounds=await page.locator(canvasSelector).boundingBox();
    assert(canvasBounds&&canvasBounds.height>=viewport.height*.95&&canvasBounds.width>=viewport.width*.95,"canvas fills viewport");
    assert.equal(await page.getByRole("dialog").count(),0);
    assert.equal(await page.locator("header[data-global-header]").count(),0);
    const graph=page.locator(canvasSelector);
    assert.equal(await graph.count(),1);
    await settled(page);
    const initialCount=BigInt(initialPreview.count.replaceAll(",",""));
    const beforeScale=await graph.getAttribute("data-scale");
    await page.getByRole("button",{name:"Zoom in",exact:true}).click();
    await page.waitForFunction(s=>document.querySelector('canvas[data-engine="kaspa-graph-inspector"]').dataset.scale!==s,beforeScale);
    await page.getByRole("button",{name:"Pan left",exact:true}).click();
    await page.getByRole("button",{name:"Back to latest"}).click();
    await settled(page);
    const centers=JSON.parse(await graph.getAttribute("data-visible-blocks"));
    const chosen=centers.find(b=>b.x>30&&b.x<viewport.width-110&&b.y>60&&b.y<viewport.height-60)??centers[0];
    const box=await graph.boundingBox();
    assert(box&&chosen,"actual KGI sprite positions available");
    // Use the original Pixi hit target, not a simulated DOM node.
    if(name==="mobile") await page.touchscreen.tap(box.x+chosen.x,box.y+chosen.y);
    else await page.mouse.click(box.x+chosen.x,box.y+chosen.y);
    await page.getByTestId("dag-details").waitFor();
    assert.match(await page.getByTestId("dag-details").innerText(),new RegExp(chosen.hash));
    await page.getByRole("button",{name:"Close block details"}).click();
    await page.locator(".qaspa-dag-full__inspect summary").click();
    await page.getByRole("combobox",{name:"Inspect block"}).selectOption(chosen.hash);
    assert.match(await page.getByTestId("dag-details").innerText(),new RegExp(chosen.hash));
    await page.getByRole("button",{name:"Back to latest"}).click();
    await settled(page);
    await page.screenshot({path:new URL(name+"-kgi-full-dark.png",output).pathname,animations:"disabled",timeout:30_000});
    await page.getByRole("button",{name:"Dark theme"}).click();
    await page.waitForFunction(s=>document.querySelector(s)?.dataset.theme==="light",canvasSelector);
    await settled(page);
    await verifyGraph(page);
    await page.screenshot({path:new URL(name+"-kgi-full-light.png",output).pathname,animations:"disabled",timeout:30_000});
    phase="theme reset and socket wake";
    await page.getByRole("button",{name:"Light theme"}).click();
    phase="waiting for dark theme";
    await page.waitForFunction(()=>document.documentElement.dataset.theme==="dark");
    phase="settling dark theme";
    await settled(page);
    const beforeMotion=Number(await graph.getAttribute("data-motion-count"));
    const initialX=await graph.getAttribute("data-timeline-x");
    // Start measuring only after closing the other document. One poller per
    // document, not a fictitious global singleton across browser tabs.
    for(let i=0;i<100&&inFlight;i++)await page.waitForTimeout(100);
    assert.equal(inFlight,0);
    measureSinglePage=true;
    const eventsBeforeMining=socketEvents();
    if(live){
      assert(process.env.LIVE_DAG_START_MINING);
      outage=true; // prove the graph moves without a fresh REST snapshot
      await writeFile(process.env.LIVE_DAG_START_MINING,"ready\n");
    }else {
      phase="waiting for fullscreen socket";
      // This is a new document: no earlier fixture hints have been sent to
      // its socket. Start directly after a completed step-zero REST poll,
      // so neither pending retries nor a nearly due fallback can pass.
      for(let i=0;i<100&&joinedCount()!==1;i++)await page.waitForTimeout(30);
      assert.equal(joinedCount(),1,"only the fullscreen fixture socket is subscribed");
      // A response may be aborted after its headers arrive. Playwright's
      // response.finished() can then remain pending, so wait for a completed
      // request instead and verify its response. Failed requests are excluded.
      phase="waiting for completed REST poll";
      const request=await page.waitForEvent("requestfinished",{
        predicate:r=>r.url()===url+"/api/landing-dag"&&r.method()==="GET",
        timeout:10_000,
      });
      const response=await request.response();
      assert(response?.ok(),"completed fixture poll must succeed");
      assert.equal(inFlight,0);
      firstStepOneRequest=0;
      step=1;
      const started=Date.now();
      wake(dagFixture(step).blocks.at(-1).hash);
      phase="waiting for socket-driven graph update";
      await page.waitForFunction(({s,old})=>{
        const raw=document.querySelector(s)?.dataset.renderedGraph;
        return raw&&JSON.parse(raw).hashes.some(h=>!old.includes(h));
      },{s:canvasSelector,old:initial.hashes},{timeout:20_000});
      assert(firstStepOneRequest>=started&&firstStepOneRequest-started<2500,"socket wake must request fresh index data before the three-second fallback");
    }
    await page.waitForFunction(({s,old})=>{
      const raw=document.querySelector(s)?.dataset.renderedGraph;
      return raw&&JSON.parse(raw).hashes.some(h=>!old.includes(h));
    },{s:canvasSelector,old:initial.hashes},{timeout:90_000});
    await page.waitForFunction(({s,old})=>Number(document.querySelector(s)?.dataset.motionCount)>old,
      {s:canvasSelector,old:beforeMotion},{timeout:20_000});
    if(!live)await settled(page); // live arrivals can keep the renderer continuously animating
    if(!live)assert.notEqual(await graph.getAttribute("data-timeline-x"),initialX,"original KGI timeline moves for a new group");
    const next=await verifyGraph(page);
    if(live){
      assert(socketEvents()>eventsBeforeMining,"real node Socket.IO block events reached browser after mining started");
      const shown=await page.waitForFunction(({s,old})=>{
        const raw=document.querySelector(s)?.dataset.visibleBlocks;
        return raw&&JSON.parse(raw).find(block=>!old.includes(block.hash))?.hash;
      },{s:canvasSelector,old:initial.hashes},{timeout:20_000});
      const visibleHash=await shown.jsonValue();
      await shown.dispose();
      const emitted=new Set(observedHeaders().map(b=>b.hash));
      assert(emitted.has(visibleHash),"actual new node header is visible in the KGI viewport before REST recovery");
      outage=false;
      await status(page,"live").waitFor({timeout:60_000});
    }
    assert(next.hashes.some(h=>!initial.hashes.includes(h)));
    const retained=await readGraph(page);
    phase="outage and recovery";
    outage=true;
    await status(page,"delayed").waitFor({timeout:30_000});
    if(!live)assert.deepEqual(await readGraph(page),retained);
    else await verifyGraph(page);
    outage=false;
    await status(page,"live").waitFor({timeout:40_000});
    await verifyGraph(page);
    if(!live) {
      phase="invalid response and visibility recovery";
      invalid=true;
      await status(page,"delayed").waitFor({timeout:30_000});
      await verifyGraph(page);
      invalid=false;
      await status(page,"live").waitFor({timeout:30_000});
      await page.evaluate(()=>{Object.defineProperty(document,"hidden",{configurable:true,get:()=>true});document.dispatchEvent(new Event("visibilitychange"));});
      await status(page,"delayed").waitFor();
      const pausedRequests=requests;
      await page.waitForTimeout(3500);
      assert.equal(requests,pausedRequests,"hidden page must not poll");
      await page.evaluate(()=>{delete document.hidden;document.dispatchEvent(new Event("visibilitychange"));});
      await status(page,"live").waitFor();
      assert(requests>pausedRequests);
      await settled(page);
      // The visibility cycle must restart the original TweenJS driver, not
      // merely register the next frame's sprites without moving the timeline.
      const resumedX=await graph.getAttribute("data-timeline-x");
      const resumedMotion=Number(await graph.getAttribute("data-motion-count"));
      step=2;wake(dagFixture(step).blocks.at(-1).hash);
      await page.waitForFunction(({s,old})=>Number(document.querySelector(s)?.dataset.motionCount)>old,
        {s:canvasSelector,old:resumedMotion},{timeout:20_000});
      await settled(page);
      assert.notEqual(await graph.getAttribute("data-timeline-x"),resumedX,"KGI tween driver resumes after hidden-page pause");
      await verifyGraph(page);
      await page.emulateMedia({reducedMotion:"reduce"});
      phase="reduced motion";
      await settled(page);
      if(name==="desktop"){
        const bounds=await graph.boundingBox();
        const centers=JSON.parse(await graph.getAttribute("data-visible-blocks"));
        const center=centers.find(b=>b.x>60&&b.x<viewport.width-120&&b.y>100&&b.y<viewport.height-80);
        assert(bounds&&center,"visible KGI hover target");
        await page.mouse.move(2,2);
        await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(resolve)));
        const beforeHover=await graph.screenshot({animations:"disabled"});
        await page.mouse.move(bounds.x+center.x,bounds.y+center.y);
        await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(resolve)));
        const afterHover=await graph.screenshot({animations:"disabled"});
        assert(!beforeHover.equals(afterHover),"reduced-motion canvas paints pointer feedback");
      }
    }
    const dim=await page.evaluate(()=>({width:innerWidth,doc:document.documentElement.scrollWidth}));
    assert(dim.doc<=dim.width+1,JSON.stringify(dim));
    assert.deepEqual(errors,[]);
    measureSinglePage=false;
    if(live){
      await page.goto(url,{waitUntil:"domcontentloaded"});
      await page.locator("#live-blockdag").scrollIntoViewIfNeeded();
      await page.waitForFunction(old=>BigInt(document.querySelector('[data-testid="dag-count"]')?.getAttribute("data-value")?.replaceAll(",","")||"0")>BigInt(old),String(initialCount),{timeout:100_000});
      await verifyGraph(page);
    }
    phase="context shutdown";
    await context.close();
    clearTimeout(watchdog);
    evidence.push({profile:name,engine:initial.engine,initialBlocks:initial.hashes.length,initialEdges:initial.edges.length,initialCount:String(initialCount),source:live?"real loopback DevNet API":"deterministic test fixture",originalMotion:true,separateRoute:true});
    console.log("KGI browser PASS",name,evidence.at(-1));
  }
  if (!explorerDag) assert.equal(maxInFlight,1,"one non-overlapping poller in a single document");
  await writeFile(new URL(live?"dag-live-result.json":"dag-result.json",output),JSON.stringify({result:"PASS",evidence,requests,maxInFlight,socketEvents:socketEvents()},null,2));
} finally {
  await closeBrowserFixture(browser, close);
}
