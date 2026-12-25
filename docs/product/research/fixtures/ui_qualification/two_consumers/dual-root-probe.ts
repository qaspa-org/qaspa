import assert from 'node:assert/strict';
import { chromium } from 'playwright';
const browser = await chromium.launch({ headless: true });
try {
  for (const firstToUnmount of ['first', 'second'] as const) {
    const context = await browser.newContext();
    const page = await context.newPage();
    try {
      await page.goto('http://127.0.0.1:18891/?dual=1', { waitUntil: 'networkidle' });
      const a = page.getByRole('textbox', { name: 'First search' });
      const b = page.getByRole('textbox', { name: 'Second search' });
      await a.fill('first-only'); await b.fill('second-only');
      assert.equal(await a.inputValue(), 'first-only'); assert.equal(await b.inputValue(), 'second-only');
      const backgrounds = await Promise.all([a, b].map(field => field.evaluate(e => {
        const colors: string[] = [];
        for (let node: Element | null = e; node; node = node.parentElement) colors.push(getComputedStyle(node).backgroundColor);
        return colors;
      })));
      console.log(JSON.stringify({ phase: 'theme-check', firstToUnmount, backgrounds }));
      assert.ok(backgrounds[0]!.includes('rgb(232, 249, 232)'));
      assert.ok(backgrounds[1]!.includes('rgb(255, 243, 223)'));
      const ancestorColors = async (field: typeof a) => field.evaluate(e => {
        const colors: string[] = [];
        for (let node: Element | null = e; node; node = node.parentElement) colors.push(getComputedStyle(node).backgroundColor);
        return colors;
      });
      await page.locator('#root').getByRole('button', { name: 'Switch theme' }).click();
      assert.ok((await ancestorColors(a)).includes('rgb(255, 243, 223)'));
      assert.ok((await ancestorColors(b)).includes('rgb(255, 243, 223)'));
      await page.locator('#second-root').getByRole('button', { name: 'Switch theme' }).click();
      assert.ok((await ancestorColors(a)).includes('rgb(255, 243, 223)'));
      assert.ok((await ancestorColors(b)).includes('rgb(232, 249, 232)'));
      console.log(JSON.stringify({ phase: 'independent-theme-change', firstToUnmount, passed: true }));
      await page.getByRole('button', { name: firstToUnmount === 'first' ? 'Unmount first' : 'Unmount second' }).click();
      assert.equal(await (firstToUnmount === 'first' ? a : b).count(), 0);
      assert.equal(await (firstToUnmount === 'first' ? b : a).inputValue(), firstToUnmount === 'first' ? 'second-only' : 'first-only');
      console.log(JSON.stringify({ firstToUnmount, separateValues: true, separateThemes: true, survivorPreserved: true }));
    } finally { await context.close(); }
  }
} finally { await browser.close(); }
