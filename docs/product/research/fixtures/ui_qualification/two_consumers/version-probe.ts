import assert from 'node:assert/strict';
import { chromium } from 'playwright';
const version = process.env.SPIKE_VERSION;
if (version !== '0.0.1' && version !== '0.0.2') throw new Error('SPIKE_VERSION must be 0.0.1 or 0.0.2');
const browser = await chromium.launch({ headless: true });
try {
  for (const [port, label] of [[18890, 'Address'], [18891, 'Search']] as const) {
    const context = await browser.newContext();
    const page = await context.newPage();
    try {
      await page.goto(`http://127.0.0.1:${port}/`, { waitUntil: 'networkidle' });
      const field = page.getByRole('textbox', { name: label });
      await field.fill('');
      const required = await page.getByText('Required', { exact: true }).count();
      const color = await page.getByText(label, { exact: true }).evaluate(element => getComputedStyle(element).color);
      assert.equal(required, version === '0.0.2' ? 1 : 0);
      if (version === '0.0.2') assert.equal(color, 'rgb(8, 112, 90)');
      else assert.notEqual(color, 'rgb(8, 112, 90)');
      console.log(JSON.stringify({ port, version, required, color }));
    } finally { await context.close(); }
  }
} finally { await browser.close(); }
