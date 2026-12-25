// Run from a test-tools directory containing playwright and @axe-core/playwright.
// SPIKE_WEB_ROOT must be an isolated Expo web export with synthetic data.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { chromium } from 'playwright';
import AxeBuilder from '@axe-core/playwright';
const root=path.resolve(process.env.SPIKE_WEB_ROOT || '');
assert(fs.existsSync(path.join(root,'index.html')),'export must contain index.html');
const strict = process.env.SPIKE_STRICT_CSP === '1';
const csp = "default-src 'self'; script-src 'self'; style-src 'self' 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=' 'sha256-441zG27rExd4/il+NvIqyL8zFx5XmyNQtE381kSkUJk=' 'sha256-nzTgYzXYDNe6BAHiiI7NNlfK8n/auuOAhh2t92YvuXo='; img-src 'self' data:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";
const mime={'.html':'text/html','.js':'text/javascript','.css':'text/css','.png':'image/png','.woff2':'font/woff2'};
const server=http.createServer((req,res)=>{
  const rel=decodeURIComponent(new URL(req.url,'http://localhost').pathname).replace(/^\/+/, '');
  let file=path.resolve(root,rel||'index.html');
  if(!file.startsWith(root+path.sep)||!fs.existsSync(file)||fs.statSync(file).isDirectory())file=path.join(root,'index.html');
  const headers={'Content-Type':mime[path.extname(file)]||'application/octet-stream'};
  if(strict)headers['Content-Security-Policy']=csp;
  res.writeHead(200,headers);fs.createReadStream(file).pipe(res);
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
const browser=await chromium.launch({headless:true});let failed=false;
try {
 for(const viewport of [{width:1280,height:800},{width:390,height:844},{width:667,height:320}]) {
  const context=await browser.newContext({viewport});
  await context.addInitScript(()=>{window.__csp=[];document.addEventListener('securitypolicyviolation',e=>window.__csp.push({directive:e.effectiveDirective,blocked:e.blockedURI,tag:e.target?.tagName}));});
  const page=await context.newPage();page.setDefaultTimeout(10000);const errors=[];page.on('pageerror',e=>errors.push(e.message));
  const result={};
  const scan=async()=>(await new AxeBuilder({page}).analyze()).violations.map(v=>({id:v.id,impact:v.impact,nodes:v.nodes.map(n=>n.target)}));
  try {
   await page.goto(`http://127.0.0.1:${server.address().port}/`,{waitUntil:'networkidle',timeout:60000});
   const trigger=page.getByLabel('Asset');
   result.role=await trigger.getAttribute('role');result.ariaAutocomplete=await trigger.getAttribute('aria-autocomplete');
   result.initial=await scan();
   await trigger.focus();await page.keyboard.press('Enter');
   await page.getByRole('option',{name:'Test token'}).waitFor();result.openSelect=await scan();
   await page.keyboard.press('ArrowDown');
   await page.waitForFunction(()=>document.activeElement?.textContent?.includes('Test token'));
   await page.keyboard.press('Enter');await trigger.getByText('Test token').waitFor();
   result.keyboard='PASS';
   await page.getByRole('button',{name:'Open example'}).click();await page.getByRole('dialog').waitFor();result.dialog=await scan();
   await page.getByRole('button',{name:'Close'}).click();await page.getByRole('dialog').waitFor({state:'hidden'});
   result.dimensions=await page.evaluate(()=>({scroll:document.documentElement.scrollWidth,client:document.documentElement.clientWidth}));
   assert.ok(result.dimensions.scroll<=result.dimensions.client,'horizontal overflow');
  } catch(e) {result.interactionError=e.message.split('\n')[0];failed=true;}
  result.errors=errors;result.csp=await page.evaluate(()=>window.__csp??[]);
  if(result.csp.length || errors.length || ['initial','openSelect','dialog'].some(k=>result[k]?.length))failed=true;
  console.log(JSON.stringify({viewport,result}));await context.close();
 }
} finally {await browser.close();server.close();}
if(failed)process.exitCode=1;
