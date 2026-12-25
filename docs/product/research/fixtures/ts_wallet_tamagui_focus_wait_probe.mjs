// Diagnostic only: allow up to 3 s for focus to enter the dialog before asserting.
// This differs from the original immediate-focus assertion and is not its PASS.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
const [, , source, output] = process.argv;
assert.ok(source && output);
let script = readFileSync(source, 'utf8');
const target = "        assert.equal(await dialog.evaluate(e => e.contains(document.activeElement)),true,'initial focus must be inside dialog');";
assert.ok(script.includes(target));
const wait = "        await page.waitForFunction(() => { const dialog = document.querySelector('[role=dialog]'); return !!dialog && dialog.contains(document.activeElement); }, undefined, {timeout:3000});\n";
script = script.replace(target, wait + target);
writeFileSync(output, script);
