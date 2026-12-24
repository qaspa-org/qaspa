import assert from 'node:assert/strict';
import { chromium, firefox, webkit } from 'playwright';
const requested = process.env.SPIKE_ENGINE ?? 'chromium';
if (requested !== 'chromium' && requested !== 'firefox' && requested !== 'webkit') throw new Error('invalid SPIKE_ENGINE');
const browser = await { chromium, firefox, webkit }[requested].launch({ headless: false });
let anyFailure = false;
try {
  for (const motion of ['no-preference', 'reduce'] as const) {
    const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, reducedMotion: motion });
    await context.addInitScript(() => {
      const w = window as typeof window & { focusTrace: { type: string; time: number; element: string }[] };
      w.focusTrace = [];
      for (const type of ['focusin', 'focusout']) document.addEventListener(type, event => {
        const target = event.target as Element | null;
        w.focusTrace.push({ type, time: performance.now(), element: target ? `${target.tagName}:${target.getAttribute('aria-label') ?? target.textContent?.slice(0, 30) ?? ''}` : '' });
      });
    });
    const page = await context.newPage();
    let completed = 0;
    let failure: string | null = null;
    try {
      await page.goto('http://127.0.0.1:18894/compare', { waitUntil: 'networkidle' });
      await page.bringToFront();
      assert.equal(await page.evaluate(() => document.hasFocus()), true, 'document has no focus in Xvfb');
      for (let index = 0; index < 20; index++) {
        const outer = page.getByRole('button', { name: 'Открыть диалог' });
        await outer.click();
        const dialog = page.getByRole('dialog', { name: 'Обычный диалог' });
        await dialog.waitFor();
        assert.equal(await dialog.evaluate(element => element.contains(document.activeElement)), true, 'initial dialog focus');
        await page.keyboard.press('Tab');
        assert.equal(await dialog.evaluate(element => element.contains(document.activeElement)), true, 'Tab escaped dialog');
        await page.keyboard.press('Shift+Tab');
        assert.equal(await dialog.evaluate(element => element.contains(document.activeElement)), true, 'Shift+Tab escaped dialog');
        const trigger = dialog.getByRole('combobox', { name: 'Выбор внутри диалога' });
        await trigger.click();
        await page.getByRole('option', { name: 'Вариант 4', exact: true }).waitFor();
        await page.keyboard.press('Escape');
        assert.equal(await dialog.isVisible(), true, 'first Escape closed dialog');
        await page.getByRole('option', { name: 'Вариант 4', exact: true }).waitFor({ state: 'hidden' });
        assert.equal(await trigger.evaluate(element => element === document.activeElement), true, 'nested select did not restore focus');
        await page.keyboard.press('Escape');
        await dialog.waitFor({ state: 'hidden' });
        assert.equal(await outer.evaluate(element => element === document.activeElement), true, 'dialog did not restore focus');
        completed++;
      }
    } catch (error) { failure = error instanceof Error ? error.message.split('\n')[0] ?? error.message : String(error); }
    if (failure !== null || completed !== 20) anyFailure = true;
    const trace = await page.evaluate(() => (window as typeof window & { focusTrace: unknown[] }).focusTrace);
    console.log(JSON.stringify({ engine: requested, version: browser.version(), motion, completed, failure, documentHasFocus: await page.evaluate(() => document.hasFocus()), trace }));
    await context.close();
  }
} finally { await browser.close(); }
if (anyFailure) process.exitCode = 1;
