// Transform an isolated Expo single-page export, consistently for each candidate.
// The original reset text is preserved byte-for-byte as external CSS.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
const root = resolve(process.argv[2] ?? '');
const htmlPath = resolve(root, 'index.html');
const html = readFileSync(htmlPath, 'utf8');
const matches = [...html.matchAll(/<style id="expo-reset">([\s\S]*?)<\/style>/g)];
assert.equal(matches.length, 1, 'expected exactly one Expo reset');
writeFileSync(resolve(root, '_inline-expo-reset.css'), matches[0][1]);
writeFileSync(htmlPath, html.replace(matches[0][0], '<link rel="stylesheet" href="/_inline-expo-reset.css">'));
