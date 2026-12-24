// Reconstruct a disposable UI research fixture; never writes to an existing directory.
// Usage: node materialize.mjs <candidate> <new-directory>
import assert from 'node:assert/strict';
import { appendFileSync, cpSync, mkdirSync, copyFileSync, existsSync, realpathSync, writeFileSync } from 'node:fs';
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const [, , candidate, targetArg] = process.argv;
const variants = new Set(['base', 'base-csp', 'base-ssr', 'ark', 'ark-client', 'rnr', 'tamagui', 'tamagui-labelled', 'tamagui-focus']);
assert.ok(variants.has(candidate) && targetArg, 'provide a supported candidate and a new destination');
const repo = dirname(fileURLToPath(import.meta.url));
const ui = resolve(repo, '..');
const fixtures = resolve(ui, '..');
const requestedTarget = resolve(targetArg);
const target = join(realpathSync(dirname(requestedTarget)), basename(requestedTarget));
const fromSource = relative(realpathSync(ui), target);
assert.ok(fromSource === '..' || fromSource.startsWith(`..${sep}`) || isAbsolute(fromSource), 'destination must be outside the fixture source');
assert.ok(!existsSync(target), 'destination already exists');
mkdirSync(target); // Parent must exist; avoids modifying a previous run.
writeFileSync(join(target, 'repro-case.json'), JSON.stringify({ candidate }) + '\n');
const copy = (src, dest) => { mkdirSync(dirname(dest), { recursive: true }); copyFileSync(src, dest); };
// macOS archives may contain AppleDouble metadata that Expo Router would treat as routes.
const tree = (src, dest) => cpSync(src, dest, { recursive: true, filter: path => !basename(path).startsWith('._') && basename(path) !== '.DS_Store' });
const shared = dest => {
  for (const file of ['Screen.tsx', 'ThemeContext.ts', 'theme.web.ts', 'theme.native.ts']) copy(join(ui, file), join(dest, file));
  copy(join(ui, 'components/styles.web.css'), join(dest, 'components/styles.web.css'));
  for (const part of ['Select', 'Dialog']) {
    copy(join(ui, 'components', part, 'types.ts'), join(dest, 'components', part, 'types.ts'));
    copy(join(ui, 'components', part, 'index.native.tsx'), join(dest, 'components', part, 'index.native.tsx'));
  }
};
const setComponent = (dest, component, name) => copy(join(ui, 'components', component, `${name}.web.tsx`), join(dest, 'components', component, 'index.web.tsx'));

tree(join(repo, 'runner'), join(target, 'runner'));
for (const file of ['ts_wallet_compare_check.mjs', 'ts_wallet_compare_ssr_check.mjs', 'ts_wallet_externalize_expo_reset.mjs', 'ts_wallet_expo_loopback.cjs', 'ts_wallet_rnr_common_hash_probe.mjs', 'ts_wallet_tamagui_common_hash_probe.mjs', 'ts_wallet_tamagui_focus_wait_probe.mjs', 'ts_wallet_tamagui_focus_trace_probe.mjs']) {
  copy(join(fixtures, file), join(target, 'runner', file));
}
if (candidate.startsWith('base') || candidate.startsWith('ark')) {
  tree(join(repo, 'ark-base'), target);
  copy(join(repo, 'link-workspace.mjs'), join(target, 'link-workspace.mjs'));
  // pnpm 12 requires explicit build-script decisions; this web export does not need the native watcher.
  appendFileSync(join(target, 'shell/pnpm-workspace.yaml'), "\nallowBuilds:\n  '@parcel/watcher': false\n");
  const app = join(target, 'shell/apps/app');
  tree(join(ui, 'harness/app'), join(app, 'app'));
  for (const file of ['app.json', 'app.config.js']) copy(join(ui, 'harness', file), join(app, file));
  if (candidate === 'base-csp') copy(join(ui, 'harness/variants/base-provider-layout.tsx'), join(app, 'app/_layout.tsx'));
  if (candidate === 'base-ssr' || candidate === 'ark-client') copy(join(ui, 'harness/variants/compare.metadata.tsx'), join(app, 'app/compare.tsx'));
  const dest = join(app, 'src/ui_compare');
  shared(dest);
  const select = candidate === 'base-ssr' ? 'base-ssr-adapted' : candidate === 'ark-client' ? 'ark-client-only' : candidate.startsWith('base') ? 'base' : 'ark';
  setComponent(dest, 'Select', select);
  setComponent(dest, 'Dialog', candidate.startsWith('base') ? 'base' : 'ark');
  if (candidate === 'base-csp') for (const name of ['base.web.tsx', 'base-global.web.css']) copy(join(ui, 'components/PlatformProvider', name), join(dest, 'components/PlatformProvider', name));
} else {
  const kind = candidate === 'rnr' ? 'rnr' : 'tamagui';
  const app = join(target, 'app');
  tree(join(repo, kind), app);
  copy(join(ui, 'harness/variants', `App.${kind}.tsx`), join(app, 'App.tsx'));
  for (const name of ['tsconfig.compare-web.json', 'compare-css.d.ts']) copy(join(ui, 'harness/variants', name), join(app, name));
  const dest = join(app, 'ui_compare');
  shared(dest);
  setComponent(dest, 'Select', kind);
  setComponent(dest, 'Dialog', candidate === 'tamagui-labelled' ? 'tamagui-labelled' : candidate === 'tamagui-focus' ? 'tamagui-labelled-immediate-focus' : kind);
}
console.log(JSON.stringify({ candidate, target, note: 'Research only; install dependencies and run in this disposable directory.' }));
