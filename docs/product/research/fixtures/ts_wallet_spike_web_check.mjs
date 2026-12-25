// Run in the spike's apps/desktop directory, with its local dev server running.
// Copy this file there first so Node resolves the spike's own dependencies.
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import AxeBuilder from '@axe-core/playwright';

const base = process.env.SPIKE_URL ?? 'http://127.0.0.1:18765';
const browser = await chromium.launch({ headless: true });
try {
  for (const [name, viewport] of [
    ['desktop', { width: 1280, height: 800 }],
    ['phone', { width: 390, height: 844 }],
  ]) {
    const context = await browser.newContext({ viewport });
    try {
      const page = await context.newPage();
      await page.goto(`${base}/send`, { waitUntil: 'networkidle', timeout: 60000 });
      await page.getByLabel('Recipient').fill('qabcdefghijkl');
      await page.getByLabel('Amount').fill('1,5');
      const select = page.getByRole('combobox', { name: 'Asset' });
      await select.focus();
      await page.keyboard.press('Enter');
      await page.getByRole('option', { name: 'Test token' }).waitFor();
      await page.keyboard.press('End');
      await page.keyboard.press('Enter');
      assert.match(await select.innerText(), /Test token/);
      const axe = await new AxeBuilder({ page }).analyze();
      const dimensions = await page.evaluate(() => ({
        scroll: document.documentElement.scrollWidth,
        client: document.documentElement.clientWidth,
      }));
      assert.equal(axe.violations.length, 0);
      assert.ok(dimensions.scroll <= dimensions.client);
      await page.getByRole('button', { name: 'Send' }).click();
      await page.getByText('Invalid amount').waitFor();
      console.log(JSON.stringify({ name, keyboardSelect: 'pass', axeViolations: 0,
        dimensions, commaAmount: 'rejected by spike' }));
    } finally {
      await context.close();
    }
  }
} finally {
  await browser.close();
}
