// Run in the isolated desktop spike against expo serve of one server export.
// These public synthetic values are not wallet data. Strict CSP is an additional
// negative probe: Expo's SSR HTML may contain inline bootstrap code and styles.
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import AxeBuilder from '@axe-core/playwright';
const base = process.env.SPIKE_SSR_URL ?? 'http://127.0.0.1:18781';
const browser = await chromium.launch({headless:true});
let failed = false;
try {
  for (const value of ['item-1','item-2']) {
    const context = await browser.newContext({javaScriptEnabled:false});
    const page = await context.newPage();
    page.setDefaultTimeout(5000);
    try {
      const response = await page.goto(`${base}/compare?value=${value}`, {waitUntil:'domcontentloaded'});
      const accessibleName = await page.getByRole('combobox',{name:'Основной выбор с длинной русской подписью'}).count() === 1 ? 'PASS' : 'FAIL';
      const serverTrigger = page.getByRole('combobox').first();
      const label = await serverTrigger.innerText();
      const disabled = await serverTrigger.isDisabled();
      assert.equal(response.status(),200);
      assert.match(label, value === 'item-1' ? /Вариант 1/ : /Вариант 2/);
      console.log(JSON.stringify({phase:'before-js',value,label,disabled,accessibleName,status:response.status()}));
      if (accessibleName !== 'PASS') failed=true;
    } catch(e) { failed=true; console.log(JSON.stringify({phase:'before-js',value,error:e.message})); }
    finally { await context.close(); }
  }
  for (const strict of [false,true]) {
    const context = await browser.newContext();
    const page = await context.newPage();
    page.setDefaultTimeout(5000);
    const errors = [], violations = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    await context.addInitScript(() => document.addEventListener('securitypolicyviolation', e => {
      (window.__csp ??= []).push({directive:e.effectiveDirective,blocked:e.blockedURI,tag:e.target?.tagName});
    }));
    if (strict) await page.route('**/compare?*', async route => {
      const r = await route.fetch();
      await route.fulfill({response:r,headers:{...r.headers(), 'content-security-policy':"default-src 'self'; script-src 'self'; style-src 'self' 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU='; img-src 'self' data:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'"}});
    });
    let interaction = 'PASS', accessibleName = 'NOT CHECKED';
    const axe = {};
    try {
      await page.goto(`${base}/compare?value=item-2`,{waitUntil:'networkidle',timeout:30000});
      const named = page.getByRole('combobox',{name:'Основной выбор с длинной русской подписью'});
      accessibleName = await named.count() === 1 ? 'PASS' : 'FAIL: first select has no accessible name matching its visible label';
      const trigger = page.getByRole('combobox').first();
      assert.match(await trigger.innerText(),/Вариант 2/);
      assert.equal(await trigger.isDisabled(),false,'control must be interactive after hydration');
      assert.match(await page.getByTestId('change-count').innerText(),/0/);
      if (!strict) axe.initial = (await new AxeBuilder({page}).analyze()).violations.map(v => ({id:v.id,impact:v.impact}));
      await trigger.click({timeout:5000});
      await page.getByRole('option',{name:'Вариант 3',exact:true}).waitFor({timeout:5000});
      if (!strict) axe.openSelect = (await new AxeBuilder({page}).analyze()).violations.map(v => ({id:v.id,impact:v.impact}));
      await page.getByRole('option',{name:'Вариант 3',exact:true}).click({timeout:5000});
      assert.match(await trigger.innerText(),/Вариант 3/);
      assert.match(await page.getByTestId('change-count').innerText(),/1/);
    } catch(e) { interaction = `FAIL: ${e.message.split('\n')[0]}`; }
    violations.push(...await page.evaluate(() => window.__csp ?? []));
    console.log(JSON.stringify({phase:strict?'strict-csp':'hydration',accessibleName,interaction,axe,errors,violations}));
    if (interaction !== 'PASS' || accessibleName !== 'PASS' || errors.length || violations.length || Object.values(axe).some(v=>v.length)) failed=true;
    await context.close();
  }
} finally { await browser.close(); }
if (failed) process.exitCode=1;
