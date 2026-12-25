import assert from 'node:assert/strict';
import { chromium } from 'playwright';

const base = process.env.SPIKE_SSR_URL;
if (!base || !base.startsWith('http://127.0.0.1:')) throw new Error('loopback SPIKE_SSR_URL required');
const values = ['SUBJECT_A', 'SUBJECT_B'];
const urls = values.map(subject => `${base}/qualify/alpha?subject=${subject}`);
const results = await Promise.all(urls.map(async url => {
  const response = await fetch(url, { cache: 'no-store' });
  return { status: response.status, cache: response.headers.get('cache-control'), html: await response.text() };
}));
for (let i = 0; i < values.length; i++) {
  const result = results[i];
  const value = values[i];
  assert.ok(result && value);
  assert.equal(result.status, 200);
  assert.ok(result.html.includes(value));
  assert.ok(!result.html.includes(values[1 - i]!));
  assert.ok(result.html.includes('server-or-shell'));
}
console.log(JSON.stringify({ phase: 'parallel-http', samePath: true, values, statuses: results.map(r => r.status), caches: results.map(r => r.cache), isolated: true }));
const browser = await chromium.launch({ headless: true });
try {
  for (const [i, url] of urls.entries()) {
    const context = await browser.newContext();
    const page = await context.newPage();
    const errors: string[] = [];
    page.on('pageerror', error => errors.push(error.message));
    try {
      const response = await page.goto(url, { waitUntil: 'networkidle' });
      assert.equal(response?.status(), 200);
      await page.getByTestId('hydration').getByText('hydrated').waitFor({ timeout: 15000 });
      assert.equal(await page.getByText(`Request subject: ${values[i]}`).count(), 1);
      assert.deepEqual(errors, []);
      console.log(JSON.stringify({ phase: 'hydrated', value: values[i], status: response?.status(), pageErrors: errors }));
    } finally { await context.close(); }
  }
} finally { await browser.close(); }
