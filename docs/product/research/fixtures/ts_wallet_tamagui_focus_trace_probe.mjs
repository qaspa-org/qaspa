// Diagnostic: observe active element immediately and at cumulative 100/500/2000 ms.
// Input is the hash-enabled comparison script; this checks one 1280x800 viewport.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
const [, , source, output] = process.argv;
assert.ok(source && output);
let script = readFileSync(source, 'utf8');
const sizes = '[{width:1280,height:800},{width:390,height:844},{width:667,height:320}]';
assert.ok(script.includes(sizes));
script = script.replace(sizes, '[{width:1280,height:800}]');
const marker = '        const axe = await scan();\n        assert.equal(await dialog.evaluate';
const replacement = '        const focusSnapshot = () => page.evaluate(() => ({hasFocus: document.hasFocus(), active: document.activeElement?.outerHTML.slice(0,500)}));\n        console.log("FOCUS_BEFORE_AXE", JSON.stringify(await focusSnapshot())); for (const ms of [100,400,1500]) { await page.waitForTimeout(ms); console.log("FOCUS_AFTER_WAIT", ms, JSON.stringify(await focusSnapshot())); }\n        const axe = await scan();\n        console.log("FOCUS_AFTER_AXE", JSON.stringify(await focusSnapshot()));\n        assert.equal(await dialog.evaluate';
assert.ok(script.includes(marker));
script = script.replace(marker, replacement);
writeFileSync(output, script);
