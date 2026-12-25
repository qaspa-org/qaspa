// Research-only: derive the shared harness with the two previously observed Tamagui style hashes.
// Usage: node ts_wallet_tamagui_common_hash_probe.mjs <comparison.mjs> <output.mjs>
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
const [, , source, output] = process.argv;
assert.ok(source && output);
let script = readFileSync(source, 'utf8');
const insertion = script.indexOf('const csp = ');
assert.ok(insertion >= 0 && script.includes('+ emptyStyleHash +'));
const extra = 'const extraStyleHashes = ["hNa7TAM0LgYBJAnKdDRSUK86YlEeMqPxnEjfCHAiQeA=", "6ebd2uBfjbj25FR16ZW+OMRDif+UM94zUCimD3WA0Io="].map(x => ` ${String.fromCharCode(39)}sha256-${x}${String.fromCharCode(39)}`).join("");\n';
script = script.slice(0, insertion) + extra + script.slice(insertion);
script = script.replace('+ emptyStyleHash +', '+ emptyStyleHash + extraStyleHashes +');
writeFileSync(output, script);
