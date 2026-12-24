import assert from 'node:assert/strict';
import { chromium } from 'playwright';

const browser = await chromium.launch({ headless: true });
try {
  for (const [name, port] of [['all', 18887], ['omit-reset', 18888]] as const) {
    const context = await browser.newContext();
    await context.addInitScript(() => {
      const w = window as typeof window & { cspEvents: string[] };
      w.cspEvents = [];
      document.addEventListener('securitypolicyviolation', e => w.cspEvents.push(e.effectiveDirective));
    });
    const page = await context.newPage();
    try {
      const response = await page.goto(`http://127.0.0.1:${port}/qualify/alpha`, { waitUntil: 'networkidle' });
      await page.getByTestId('hydration').getByText('hydrated').waitFor();
      const result = await page.evaluate(() => ({
        csp: (window as typeof window & { cspEvents: string[] }).cspEvents,
        styles: Array.from(document.querySelectorAll('style')).map(e => ({ id: e.id || null, length: e.textContent?.length ?? 0, enabled: e.sheet !== null })),
      }));
      assert.equal(response?.status(), 200);
      assert.ok(response?.headers()['content-security-policy']);
      const reset = result.styles.find(s => s.id === 'expo-reset');
      assert.equal(reset?.enabled, name === 'all');
      if (name === 'all') assert.ok(result.styles.every(s => s.enabled));
      else assert.ok(result.csp.includes('style-src-elem'));
      console.log(JSON.stringify({ name, ...result }));
    } finally { await context.close(); }
  }
} finally { await browser.close(); }
