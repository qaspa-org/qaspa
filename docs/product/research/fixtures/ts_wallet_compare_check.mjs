// Run a copy from the isolated spike's apps/desktop directory.
// SPIKE_WEB_ROOT points at one exported SPA. All results, including failures,
// are retained; CSP events and failed assertions make the exit status non-zero.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import os from 'node:os';
import { chromium, _electron as electron } from 'playwright';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const axeRequire = createRequire(require.resolve('@axe-core/playwright'));
const axeSource = axeRequire('axe-core').source;

const root = path.resolve(process.env.SPIKE_WEB_ROOT || '');
assert.ok(fs.existsSync(path.join(root, 'index.html')), 'SPIKE_WEB_ROOT must contain index.html');
const emptyStyleHash = process.env.SPIKE_CSP_NO_EMPTY_HASH ? "" : " 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU='";
const csp = "default-src 'self'; script-src 'self'; style-src 'self'" + emptyStyleHash + "; img-src 'self' data:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";
const types = { '.html':'text/html', '.js':'text/javascript', '.css':'text/css', '.json':'application/json', '.png':'image/png', '.woff2':'font/woff2' };
const server = http.createServer((req, res) => {
  const rel = decodeURIComponent(new URL(req.url, 'http://localhost').pathname).replace(/^\/+/, '');
  let file = path.resolve(root, rel || 'index.html');
  if (!file.startsWith(root + path.sep) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) file = path.join(root, 'index.html');
  res.writeHead(200, { 'Content-Type': types[path.extname(file)] || 'application/octet-stream', 'Content-Security-Policy': csp });
  fs.createReadStream(file).pipe(res);
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const url = `http://127.0.0.1:${server.address().port}`;
const electronMain = process.env.SPIKE_MAIN;
if (electronMain) assert.doesNotMatch(fs.readFileSync(electronMain, 'utf8'), /setAsDefaultProtocolClient/, 'test main must not register OS protocols');
const browser = electronMain ? null : await chromium.launch({ headless: true });
let failed = false;
try {
  for (const viewport of [{width:1280,height:800},{width:390,height:844},{width:667,height:320}]) {
    const userData = electronMain ? fs.mkdtempSync(path.join(os.tmpdir(), 'qaspa-compare-')) : null;
    const app = electronMain ? await electron.launch({...(process.env.SPIKE_ELECTRON_EXECUTABLE ? {executablePath:process.env.SPIKE_ELECTRON_EXECUTABLE} : {}), args:[electronMain], env:{...process.env, SPIKE_WEB_ROOT:root, SPIKE_USERDATA:userData, SPIKE_HEADLESS:process.env.SPIKE_SHOW_WINDOW ? '0' : '1', SPIKE_CSP:csp}}) : null;
    const context = app ? app.context() : await browser.newContext({ viewport });
    const externalRequests = [];
    if (app) await context.route(/^https?:\/\//, route => { externalRequests.push(route.request().url()); return route.abort(); });
    await context.addInitScript(() => {
      window.__violations = [];
      document.addEventListener('securitypolicyviolation', e => window.__violations.push({ directive:e.effectiveDirective, disposition:e.disposition, blocked:e.blockedURI, source:e.sourceFile, sample:e.sample, tag:e.target?.tagName ?? null, content:e.target?.textContent ?? null }));
    });
    const page = app ? await app.firstWindow() : await context.newPage();
    if (app) await page.setViewportSize(viewport);
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    const results = {};
    const step = async (name, run) => { try { results[name] = await run() ?? 'PASS'; } catch (e) { failed = true; results[name] = `FAIL: ${e.message.split('\n')[0]}`; } };
    try {
      await page.goto(`${app ? 'app://qaspa' : url}/compare`, { waitUntil:'networkidle', timeout:60000 });
      if (app) { await page.reload({waitUntil:'networkidle',timeout:30000}); results.offlineReload = {origin:await page.evaluate(() => location.origin), externalRequests}; if (externalRequests.length) failed=true; }
      await page.evaluate(axeSource);
      const scan = () => page.evaluate(async () => await window.axe.run(document));
      await step('initial', async () => {
        await page.getByRole('heading', {name:'Сравнение интерфейсов'}).waitFor({timeout:10000});
        const sizes = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
        assert.ok(sizes[0] <= sizes[1], `horizontal overflow ${sizes}`);
        assert.equal(await page.getByRole('combobox',{name:'Недоступный выбор'}).isDisabled(),true);
        const ids = await page.evaluate(() => [...document.querySelectorAll('[id]')].map(e => e.id));
        assert.equal(new Set(ids).size,ids.length,'duplicate DOM ids');
        const rnwRules = await page.evaluate(() => document.getElementById('react-native-stylesheet')?.sheet?.cssRules.length ?? 0);
        assert.ok(rnwRules > 0, 'RNW stylesheet must contain rules');
        return { sizes, rnwRules, axe:(await scan()).violations.map(v => ({id:v.id,impact:v.impact,nodes:v.nodes.map(n => ({target:n.target, summary:n.failureSummary}))})) };
      });
      await step('selectKeyboard', async () => {
        const trigger = page.getByRole('combobox', {name:'Основной выбор с длинной русской подписью'});
        await trigger.focus(); await page.keyboard.press('Enter');
        await page.getByRole('option', {name:'Вариант 2',exact:true}).waitFor({timeout:5000});
        const axe = await scan();
        const optionBox = await page.getByRole('option', {name:'Вариант 2',exact:true}).boundingBox();
        results.selectBox = optionBox;
        assert.ok(optionBox && optionBox.width > 0 && optionBox.height > 0 && optionBox.x < viewport.width && optionBox.x + optionBox.width > 0 && optionBox.y < viewport.height && optionBox.y + optionBox.height > 0, 'select option must intersect viewport');
        const baseRulePresent = await page.evaluate(() => [...document.styleSheets].some(sheet => { try { return [...sheet.cssRules].some(rule => rule.cssText.includes('base-ui-disable-scrollbar')); } catch { return false; } }));
        await page.keyboard.press('ArrowDown'); await page.keyboard.press('Enter');
        assert.match(await trigger.innerText(), /Вариант 2/);
        assert.match(await page.getByTestId('change-count').innerText(), /1/);
        await trigger.click();
        await page.getByRole('option',{name:'Вариант 3',exact:true}).waitFor();
        await page.keyboard.press('Escape');
        assert.match(await trigger.innerText(), /Вариант 2/);
        assert.match(await page.getByTestId('change-count').innerText(), /1/);
        return {optionBox, baseRulePresent, axe:axe.violations.map(v => ({id:v.id,impact:v.impact,nodes:v.nodes.map(n => ({target:n.target, summary:n.failureSummary}))}))};
      });
      await step('nestedDialog', async () => {
        await page.getByRole('button', {name:'Открыть диалог'}).click();
        const dialog = page.getByRole('dialog', {name:'Обычный диалог'});
        await dialog.waitFor({timeout:5000});
        const axe = await scan();
        assert.equal(await dialog.evaluate(e => e.contains(document.activeElement)),true,'initial focus must be inside dialog');
        await page.keyboard.press('Tab');
        assert.equal(await dialog.evaluate(e => e.contains(document.activeElement)),true,'Tab must stay in dialog');
        await page.keyboard.press('Shift+Tab');
        assert.equal(await dialog.evaluate(e => e.contains(document.activeElement)),true,'Shift+Tab must stay in dialog');
        const nested = dialog.getByRole('combobox', {name:'Выбор внутри диалога'});
        await nested.click();
        await page.getByRole('option', {name:'Вариант 4',exact:true}).waitFor({timeout:5000});
        await page.keyboard.press('Escape');
        assert.equal(await dialog.isVisible(), true, 'first Escape must close only the select');
        await page.getByRole('option', {name:'Вариант 4',exact:true}).waitFor({state:'hidden',timeout:5000});
        await nested.click();
        await page.getByRole('option', {name:'Вариант 4',exact:true}).click({timeout:5000});
        assert.match(await dialog.innerText(), /Вариант 4/);
        await page.keyboard.press('Escape');
        await dialog.waitFor({state:'hidden',timeout:5000});
        await page.getByRole('button', {name:'Открыть диалог'}).waitFor();
        assert.equal(await page.getByRole('button', {name:'Открыть диалог'}).evaluate(e => e === document.activeElement), true, 'focus returns to dialog trigger');
        return {axe:axe.violations.map(v => ({id:v.id,impact:v.impact,nodes:v.nodes.map(n => ({target:n.target, summary:n.failureSummary}))}))};
      });
      await step('theme', async () => { await page.getByRole('button', {name:'Переключить тему'}).click(); assert.match(await page.getByRole('button', {name:'Переключить тему'}).innerText(), /light/); });
      results.csp = await page.evaluate(() => window.__violations);
      results.errors = errors;
      if (results.csp.length || errors.length || Object.values(results).some(x => x && typeof x === 'object' && x.axe?.length)) failed = true;
      console.log(JSON.stringify({viewport, results}));
    } finally { if (app) { await app.close(); fs.rmSync(userData, {recursive:true,force:true}); } else await context.close(); }
  }
} finally { if (browser) await browser.close(); server.close(); }
if (failed) process.exitCode = 1;
