// Run from the isolated spike's apps/desktop with SPIKE_MAIN and SPIKE_CANDIDATE.
// Exercises saved historical web exports only; this is not a native or SSR test.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { _electron as electron } from 'playwright';
const candidate = process.env.SPIKE_CANDIDATE;
const root = process.env.SPIKE_WEB_ROOT;
const main = process.env.SPIKE_MAIN;
assert.ok(['rnr','tamagui'].includes(candidate) && root && main);
assert.doesNotMatch(fs.readFileSync(main,'utf8'),/setAsDefaultProtocolClient/);
const hashes = candidate === 'rnr'
  ? ['441zG27rExd4/il+NvIqyL8zFx5XmyNQtE381kSkUJk=', 'nzTgYzXYDNe6BAHiiI7NNlfK8n/auuOAhh2t92YvuXo=']
  : ['hNa7TAM0LgYBJAnKdDRSUK86YlEeMqPxnEjfCHAiQeA=', '6ebd2uBfjbj25FR16ZW+OMRDif+UM94zUCimD3WA0Io='];
let failed = false;
for (const negative of [false,true]) {
  const chosen = [...hashes];
  if (negative) chosen[0] = (chosen[0][0] === 'A' ? 'B' : 'A') + chosen[0].slice(1);
  const csp = `default-src 'self'; script-src 'self'; style-src 'self' 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=' ${chosen.map(h=>`'sha256-${h}'`).join(' ')}; img-src 'self' data:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'`;
  const userData=fs.mkdtempSync(path.join(os.tmpdir(),'qaspa-hash-check-'));
  const app=await electron.launch({args:[main],env:{...process.env,SPIKE_WEB_ROOT:root,SPIKE_USERDATA:userData,SPIKE_HEADLESS:'1',SPIKE_CSP:csp}});
  try {
    await app.context().addInitScript(()=>{window.__csp=[];document.addEventListener('securitypolicyviolation',e=>window.__csp.push({directive:e.effectiveDirective,blocked:e.blockedURI,tag:e.target?.tagName}));});
    const p=await app.firstWindow(); p.setDefaultTimeout(5000);
    for (const viewport of [{width:1280,height:800},{width:390,height:844},{width:667,height:320}]) {
      const errors=[];p.on('pageerror',e=>errors.push(e.message));
      let interactions='PASS';
      try {
        await p.setViewportSize(viewport); await p.reload({waitUntil:'networkidle'});
        await p.getByLabel('Amount').waitFor();
        const select=candidate==='rnr' ? p.getByLabel('Asset') : p.getByRole('combobox',{name:'Asset'});
        await select.focus();await p.keyboard.press('Enter');
        const option = p.getByRole('option',{name:'Test token'});
        await option.waitFor();
        await option.click();
        await select.getByText('Test token').waitFor();
        for(let i=0;i<2;i++) {await p.getByRole('button',{name:'Open example'}).click();await p.getByRole('dialog').waitFor();await p.getByRole('button',{name:'Close'}).click();await p.getByRole('dialog').waitFor({state:'hidden'});}
      } catch(e) {interactions=`FAIL: ${e.message.split('\n')[0]}`;}
      const violations=await p.evaluate(()=>window.__csp??[]);
      console.log(JSON.stringify({candidate,negative,viewport,interactions,errors,violations}));
      if(errors.length || interactions!=='PASS' || (negative ? !violations.some(v=>v.directive==='style-src-elem') : violations.length!==0)) failed=true;
    }
  } finally {await app.close();fs.rmSync(userData,{recursive:true,force:true});}
}
if(failed)process.exitCode=1;
