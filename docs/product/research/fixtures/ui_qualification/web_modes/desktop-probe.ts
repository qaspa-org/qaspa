import assert from 'node:assert/strict';
import { _electron as electron } from 'playwright';

const executablePath = process.env.SPIKE_ELECTRON;
const main = process.env.SPIKE_DESKTOP_MAIN;
const testFile = process.env.SPIKE_TEST_FILE_URL;
if (!executablePath || !main || !testFile?.startsWith('file://')) throw new Error('isolated Electron, main and test file required');
const instance = await electron.launch({ executablePath, args: [main], offline: true, chromiumSandbox: true, timeout: 30000 });
try {
  const context = instance.context();
  await context.addInitScript(() => {
    const w = window as typeof window & { cspEvents: string[] };
    w.cspEvents = [];
    document.addEventListener('securitypolicyviolation', event => w.cspEvents.push(event.effectiveDirective));
  });
  const page = await instance.firstWindow();
  const external: string[] = [];
  page.on('request', request => { if (/^https?:/.test(request.url())) external.push(request.url()); });
  const response = await page.reload({ waitUntil: 'networkidle' });
  await page.getByRole('textbox').waitFor({ timeout: 15000 });
  const accessibleNameCount = await page.getByRole('textbox', { name: 'Document title' }).count();
  const textboxCount = await page.getByRole('textbox').count();
  const globals = await page.evaluate(() => ({ require: typeof (window as typeof window & { require?: unknown }).require, process: typeof (window as typeof window & { process?: unknown }).process, nodeVersion: (window as typeof window & { process?: { versions?: { node?: string } } }).process?.versions?.node ?? null, url: location.href }));
  assert.equal(globals.require, 'undefined'); assert.equal(globals.nodeVersion, null);
  assert.ok(globals.url.startsWith('app://local/'));
  assert.ok(response?.headers()['content-security-policy']);
  const noSandbox = await instance.evaluate(({ app }) => app.commandLine.hasSwitch('no-sandbox'));
  assert.equal(noSandbox, false);
  await page.getByRole('textbox').fill('Synthetic document');
  await page.getByTestId('save-document').click();
  await page.getByRole('button', { name: 'Dark', exact: true }).click();
  const checks = await page.evaluate(async url => {
    const missing = await fetch('app://local/missing-test.js').then(r => r.status, () => -1);
    const file = await fetch(url).then(r => `unexpected:${r.status}`, () => 'blocked');
    const popup = window.open('about:blank');
    return { missing, file, popup: popup === null ? 'blocked' : 'opened', csp: (window as typeof window & { cspEvents: string[] }).cspEvents };
  }, testFile);
  assert.equal(checks.missing, 404); assert.equal(checks.file, 'blocked');
  assert.equal(external.length, 0);
  console.log(JSON.stringify({ phase: 'desktop', offline: true, responseStatus: response?.status(), cspHeader: response?.headers()['content-security-policy'], globals, noSandbox, accessibleNameCount, textboxCount, checks, externalRequests: external }));
  assert.equal(accessibleNameCount, 1, 'Document title textbox has no accessible name');
} finally { await instance.close(); }
