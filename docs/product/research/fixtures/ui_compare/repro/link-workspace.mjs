// Research fixture only: link the installed web adapter into the disposable Expo workspace.
import assert from 'node:assert/strict';
import { existsSync, lstatSync, mkdirSync, readFileSync, realpathSync, symlinkSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const root = dirname(fileURLToPath(import.meta.url));
const { candidate } = JSON.parse(readFileSync(join(root, 'repro-case.json'), 'utf8'));
assert.ok(candidate?.startsWith('base') || candidate?.startsWith('ark'), 'workspace link applies only to Base/Ark fixtures');
const isBase = candidate.startsWith('base');
const source = isBase ? join(root, 'shell/packages/ui/node_modules/@base-ui/react') : join(root, 'ark-deps/node_modules/@ark-ui/react');
const dest = join(root, 'shell/apps/app/node_modules', isBase ? '@base-ui/react' : '@ark-ui/react');
assert.ok(existsSync(source), 'install the corresponding pinned dependencies first');
assert.ok(existsSync(join(root, 'shell/apps/app/node_modules')), 'install the workspace first');
mkdirSync(dirname(dest), { recursive: true });
let existing = false;
try { lstatSync(dest); existing = true; } catch (error) { if (error.code !== 'ENOENT') throw error; }
if (existing) assert.equal(realpathSync(dest), realpathSync(source), 'refusing to replace a different existing link');
else symlinkSync(source, dest, 'dir');
console.log(JSON.stringify({ candidate, linked: dest }));
