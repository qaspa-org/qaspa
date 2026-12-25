import assert from 'node:assert/strict';
import { chromium } from 'playwright';
const browser = await chromium.launch({ headless: true });
try {
  for (const [mode, base] of [['static', 'http://127.0.0.1:18892'], ['server', 'http://127.0.0.1:18881']] as const) {
    const url = `${base}/qualify/alpha`;
    const noJs = await browser.newContext({ javaScriptEnabled: false });
    try {
      const page = await noJs.newPage();
      const response = await page.goto(url, { waitUntil: 'domcontentloaded' });
      const combo = page.getByRole('combobox', { name: 'Asset' });
      const count = await combo.count();
      const value = count === 1 ? await combo.innerText() : '';
      const loading = await page.getByTestId('choices-ready').innerText();
      console.log(JSON.stringify({ mode, phase: 'no-js', status: response?.status(), count, value, loading }));
      assert.equal(response?.status(), 200); assert.equal(count, 1); assert.match(value, /QSP/); assert.equal(loading, 'loading');
    } finally { await noJs.close(); }
    const context = await browser.newContext();
    const page = await context.newPage();
    const errors: string[] = [];
    page.on('pageerror', error => errors.push(error.message));
    try {
      const response = await page.goto(url, { waitUntil: 'domcontentloaded' });
      assert.equal(response?.status(), 200);
      const combo = page.getByRole('combobox', { name: 'Asset' });
      const first = await combo.innerText();
      await page.getByTestId('hydration').getByText('hydrated').waitFor();
      await page.getByTestId('choices-ready').getByText('ready').waitFor();
      const loaded = await combo.innerText();
      const before = await page.getByTestId('selection-changes').innerText();
      assert.match(first, /QSP/); assert.match(loaded, /QSP/); assert.equal(before, '0');
      await combo.click();
      await page.getByRole('option', { name: 'Test token', exact: true }).click({ timeout: 8000 });
      const after = await combo.innerText();
      const count = await page.getByTestId('selection-changes').innerText();
      assert.match(after, /Test token/); assert.equal(count, '1'); assert.deepEqual(errors, []);
      console.log(JSON.stringify({ mode, phase: 'hydration-select', first, loaded, after, changes: count, errors }));
    } finally { await context.close(); }
  }
} finally { await browser.close(); }
