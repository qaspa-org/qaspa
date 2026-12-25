import assert from 'node:assert/strict';
import { chromium } from 'playwright';
const target = process.env.SPIKE_LABEL_URL ?? 'http://127.0.0.1:18885/';
if (!target.startsWith('http://127.0.0.1:')) throw new Error('loopback target required');
const browser = await chromium.launch({ headless: true });
try {
  const page = await browser.newPage();
  const errors: string[] = [];
  page.on('pageerror', error => errors.push(error.message));
  const response = await page.goto(target, { waitUntil: 'networkidle' });
  const boxes = page.getByRole('textbox');
  console.log(JSON.stringify({ phase: 'before-assertion', status: response?.status(), body: (await page.locator('body').innerText()).slice(0, 400), errors, rawInputs: await page.locator('input').count() }));
  await boxes.first().waitFor({ state: 'attached', timeout: 5000 });
  const total = await boxes.count();
  const labelled = await page.getByRole('textbox', { name: 'Document title' }).count();
  const dom = await boxes.first().evaluate(e => ({ ariaLabel: e.getAttribute('aria-label'), id: e.id, outer: e.outerHTML.slice(0, 400) }));
  console.log(JSON.stringify({ status: response?.status(), csp: response?.headers()['content-security-policy'] ?? null, total, labelled, dom }));
  assert.equal(labelled, 1, 'Document title textbox has no accessible name');
} finally { await browser.close(); }
