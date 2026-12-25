// Research-only: derive the exact comparison harness with two observed style hashes.
// Usage: node ts_wallet_rnr_common_hash_probe.mjs <comparison.mjs> <output.mjs> [--dialog-only]
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
const [, , source, output, mode] = process.argv;
assert.ok(source && output && (mode === undefined || mode === '--dialog-only'));
let script = readFileSync(source, 'utf8');
const marker = 'const csp = ';
const insertion = script.indexOf(marker);
assert.ok(insertion >= 0);
const extra = 'const extraStyleHashes = ["441zG27rExd4/il+NvIqyL8zFx5XmyNQtE381kSkUJk=", "nzTgYzXYDNe6BAHiiI7NNlfK8n/auuOAhh2t92YvuXo="].map(x => ` ${String.fromCharCode(39)}sha256-${x}${String.fromCharCode(39)}`).join("");\n';
script = script.slice(0, insertion) + extra + script.slice(insertion);
assert.ok(script.includes('+ emptyStyleHash +'));
script = script.replace('+ emptyStyleHash +', '+ emptyStyleHash + extraStyleHashes +');
if (mode === '--dialog-only') {
  const start = script.indexOf("      await step('selectKeyboard'");
  const end = script.indexOf("      await step('nestedDialog'", start);
  assert.ok(start >= 0 && end > start);
  script = script.slice(0, start) + script.slice(end);
}
writeFileSync(output, script);
