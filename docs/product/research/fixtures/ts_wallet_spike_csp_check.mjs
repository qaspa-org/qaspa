// Isolated spike only. Run a copy from spike-ts7/apps/desktop, where Playwright
// and Electron are installed. MAIN must be a compiled test copy with OS-level
// protocol registration removed; WEB_ROOT must be a separately exported build.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { _electron as electron } from 'playwright';

const main = process.env.SPIKE_MAIN;
const webRoot = process.env.SPIKE_WEB_ROOT;
assert.ok(main && webRoot, 'SPIKE_MAIN and SPIKE_WEB_ROOT are required');
const common = "default-src 'self'; script-src 'self'; img-src 'self' data:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";

for (const [name, style, expectRules] of [
  ['strict-with-hash', "style-src 'self' 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU='", true],
  ['strict-without-hash', "style-src 'self'", false],
]) {
  const userData = fs.mkdtempSync(path.join(os.tmpdir(), 'qaspa-csp-spike-'));
  const app = await electron.launch({
    args: [main],
    env: { ...process.env, SPIKE_WEB_ROOT: webRoot, SPIKE_USERDATA: userData,
      SPIKE_HEADLESS: '1', SPIKE_CSP: `${common}; ${style}` },
  });
  try {
    // Reload after adding the listener so it also observes initial page setup.
    await app.context().addInitScript(() => {
      window.__cspViolations = [];
      document.addEventListener('securitypolicyviolation', e => {
        window.__cspViolations.push({ directive: e.violatedDirective, blocked: e.blockedURI });
      });
    });
    const page = await app.firstWindow();
    await page.reload();
    await page.getByLabel('Recipient').waitFor({ timeout: 30000 });
    const select = page.getByRole('combobox', { name: 'Asset' });
    await select.focus();
    await page.keyboard.press('Enter');
    await page.getByRole('option', { name: 'Test token' }).waitFor();
    await page.keyboard.press('End');
    await page.keyboard.press('Enter');
    assert.match(await select.innerText(), /Test token/);
    const result = await page.evaluate(() => ({
      rules: document.getElementById('react-native-stylesheet')?.sheet?.cssRules.length ?? 0,
      violations: window.__cspViolations,
      origin: location.origin,
      viewport: document.documentElement.clientWidth,
      scroll: document.documentElement.scrollWidth,
      shellBackground: getComputedStyle(document.querySelector('[role="main"]').parentElement).backgroundColor,
    }));
    if (expectRules) {
      assert.ok(result.rules > 0, 'RNW stylesheet must contain active rules');
      assert.equal(result.violations.length, 0);
      assert.ok(result.scroll <= result.viewport);
      assert.equal(result.shellBackground, 'rgb(11, 15, 20)');
    } else {
      assert.equal(result.rules, 0, 'negative control must block RNW style rules');
      assert.ok(result.violations.some(v => v.directive.startsWith('style-src')));
    }
    console.log(JSON.stringify({ name, keyboardSelect: 'pass', ...result }));
  } finally {
    await app.close();
    fs.rmSync(userData, { recursive: true, force: true });
  }
}
