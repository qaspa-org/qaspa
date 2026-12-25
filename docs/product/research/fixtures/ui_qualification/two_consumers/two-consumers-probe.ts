import assert from 'node:assert/strict';
import { chromium } from 'playwright';
const browser = await chromium.launch({ headless: true });
try {
  const contexts = await Promise.all([browser.newContext(), browser.newContext()]);
  try {
    const pages = await Promise.all(contexts.map(c => c.newPage()));
    const specs = [
      { port: 18890, label: 'Address', initial: 'qsp', next: 'other', heading: 'Consumer A' },
      { port: 18891, label: 'Search', initial: 'first', next: 'second', heading: 'Consumer B' },
    ] as const;
    for (const [index, spec] of specs.entries()) {
      const page = pages[index]!;
      const errors: string[] = [];
      page.on('pageerror', error => errors.push(error.message));
      const response = await page.goto(`http://127.0.0.1:${spec.port}/`, { waitUntil: 'networkidle' });
      assert.equal(response?.status(), 200);
      await page.getByText(spec.heading).waitFor();
      const field = page.getByRole('textbox', { name: spec.label });
      await field.fill(`independent-${index}`);
      assert.equal(await field.inputValue(), `independent-${index}`);
      const value = page.getByTestId('selected');
      const events = page.getByTestId('events');
      assert.equal(await value.innerText(), spec.initial);
      await page.getByRole('button', { name: 'Open', exact: true }).click();
      await page.getByRole('button', { name: 'Highlight other', exact: true }).click();
      assert.equal(await value.innerText(), spec.initial);
      await page.getByRole('button', { name: 'Cancel', exact: true }).click();
      assert.equal(await value.innerText(), spec.initial);
      await page.getByRole('button', { name: 'Open', exact: true }).click();
      await page.getByRole('button', { name: 'Highlight disabled', exact: true }).click();
      await page.getByRole('button', { name: 'Confirm', exact: true }).click();
      assert.equal(await value.innerText(), spec.initial); assert.equal(await events.innerText(), '0');
      await page.getByRole('button', { name: 'Open', exact: true }).click();
      await page.getByRole('button', { name: 'Highlight other', exact: true }).click();
      await page.getByRole('button', { name: 'Confirm', exact: true }).click();
      assert.equal(await value.innerText(), spec.next); assert.equal(await events.innerText(), '1');
      await page.getByRole('button', { name: 'Open', exact: true }).click();
      await page.getByRole('button', { name: 'Highlight other', exact: true }).click();
      await page.getByRole('button', { name: 'Confirm', exact: true }).click();
      assert.equal(await events.innerText(), '1'); assert.deepEqual(errors, []);
      console.log(JSON.stringify({ consumer: spec.heading, status: response?.status(), field: 'PASS', cancel: 'PASS', disabled: 'PASS', selection: 'PASS', repeat: 'PASS', errors }));
    }
    assert.equal(await pages[0]!.getByRole('textbox', { name: 'Address' }).inputValue(), 'independent-0');
    await contexts[0]!.close();
    assert.equal(await pages[1]!.getByRole('textbox', { name: 'Search' }).inputValue(), 'independent-1');
    assert.equal(await pages[1]!.getByTestId('selected').innerText(), 'second');
    console.log(JSON.stringify({ isolation: 'separate contexts, A closed first; B state retained' }));
  } finally { await Promise.all(contexts.map(c => c.close())); }
} finally { await browser.close(); }
