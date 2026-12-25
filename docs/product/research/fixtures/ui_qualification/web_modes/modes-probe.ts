import assert from 'node:assert/strict';
import { chromium } from 'playwright';

const staticBase = 'http://127.0.0.1:18882/preview';
const spaBase = 'http://127.0.0.1:18883';
const strictBase = 'http://127.0.0.1:18884';
const clean = (html: string) => html.replace(/<[^>]*>/g, ' ').replace(/\s+/g, ' ');
const first = await Promise.all(['alpha', 'beta'].map(async id => {
  const response = await fetch(`${staticBase}/qualify/${id}`);
  const html = await response.text();
  assert.equal(response.status, 200);
  assert.match(clean(html), new RegExp(`Public route\\s+${id}`));
  assert.match(html, /server-or-shell/);
  return { id, status: response.status };
}));
const missingStatic = await fetch(`${staticBase}/qualify/gamma`);
const missingStaticAsset = await fetch(`${staticBase}/missing-asset.js`);
assert.equal(missingStatic.status, 404);
assert.equal(missingStaticAsset.status, 404);
const navigation = await fetch(`${spaBase}/qualify/alpha`, { headers: { accept: 'text/html' } });
const shell = await navigation.text();
assert.equal(navigation.status, 200);
assert.ok(!clean(shell).includes('Public route alpha'));
const missingAsset = await fetch(`${spaBase}/missing-asset.js`, { headers: { accept: 'text/html' } });
assert.equal(missingAsset.status, 404);
console.log(JSON.stringify({ phase: 'http', staticPreJS: first, staticUnknown: missingStatic.status, staticMissingAsset: missingStaticAsset.status, spaNavigation: navigation.status, spaIsShell: true, spaMissingAsset: missingAsset.status }));

const browser = await chromium.launch({ headless: true });
try {
  for (const [name, url] of [
    ['spa', `${spaBase}/qualify/alpha`],
    ['static-root', 'http://127.0.0.1:18885/qualify/alpha'],
    ['static-corrected', 'http://127.0.0.1:18886/preview/qualify/alpha'],
    ['static-subdir', `${staticBase}/qualify/alpha`],
    ['static-strict', `${strictBase}/qualify/alpha`],
  ] as const) {
    const context = await browser.newContext();
    await context.addInitScript(() => {
      const w = window as typeof window & { cspEvents: { directive: string; blocked: string }[] };
      w.cspEvents = [];
      document.addEventListener('securitypolicyviolation', e => w.cspEvents.push({ directive: e.effectiveDirective, blocked: e.blockedURI }));
    });
    const page = await context.newPage();
    const failedRequests: string[] = [];
    const errors: string[] = [];
    page.on('response', response => { if (response.status() >= 400) failedRequests.push(`${response.status()} ${new URL(response.url()).pathname}`); });
    page.on('pageerror', error => errors.push(error.message));
    try {
      const response = await page.goto(url, { waitUntil: 'networkidle', timeout: 30000 });
      const hydrated = await page.getByTestId('hydration').getByText('hydrated').waitFor({ timeout: 5000 }).then(() => true, () => false);
      const csp = await page.evaluate(() => (window as typeof window & { cspEvents: { directive: string; blocked: string }[] }).cspEvents);
      const styles = await page.evaluate(async () => Promise.all(Array.from(document.querySelectorAll('style')).map(async element => {
        const text = element.textContent ?? '';
        const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text));
        const bytes = Array.from(new Uint8Array(digest));
        return { id: element.id || null, length: text.length, sha256: bytes.map(value => value.toString(16).padStart(2, '0')).join(''), disabled: element.sheet === null };
      })));
      console.log(JSON.stringify({ phase: 'browser', name, status: response?.status(), cspHeader: response?.headers()['content-security-policy'] ?? null, hydrated, failedRequests, errors, csp, styles }));
      if (name === 'spa') {
        assert.ok(hydrated); assert.deepEqual(errors, []);
        await page.reload({ waitUntil: 'networkidle' });
        await page.getByText('Public route alpha').waitFor();
        await page.goto(`${spaBase}/qualify/beta`, { waitUntil: 'networkidle' });
        await page.getByText('Public route beta').waitFor();
        await page.goBack({ waitUntil: 'networkidle' });
        await page.getByText('Public route alpha').waitFor();
        await page.goForward({ waitUntil: 'networkidle' });
        await page.getByText('Public route beta').waitFor();
        console.log(JSON.stringify({ phase: 'history', directReloadBackForward: true }));
      }
      if (name === 'static-root' || name === 'static-corrected') { assert.ok(hydrated); assert.deepEqual(failedRequests, []); assert.deepEqual(errors, []); }
    } finally { await context.close(); }
  }
} finally { await browser.close(); }
