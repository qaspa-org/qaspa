# Spike: full TypeScript 7.1.2 in the Expo app

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by a spike subagent; native Xcode/Gradle builds not rerun.

---

# Spike: full TypeScript 7.1.2 for Expo SDK 58 (2026-12-20)

Directory: /Volumes/Transcend/qaspa-spike-r2/spike-ts7 (a copy of spike-shell without node_modules and build artifacts; pnpm-lock.yaml was deleted and regenerated). Lint experiment with eslint: /Volumes/Transcend/qaspa-spike-r2/spike-ts7-eslint. The Qaspa repository and GitHub were not touched.
Environment: node v26.15.1, pnpm 12.30.1 (the corepack shim is broken, run directly as `~/.cache/node/corepack/v1/pnpm/12.30.1/pnpm`, `--store-dir /Volumes/Transcend/qaspa-spike-r2/.pnpm-store`), expo 58.1.4, react-native 0.88.2, expo-router 58.1.1.
The original spike already had typescript 7.1.2 in all packages except apps/app (~6.0.3), that is, two TS versions in the lock. Replacement: `sed 's/~6.0.3/7.1.2/' apps/app/package.json`, `pnpm install` (8m16s, 537 packages, without overrides).

## 1. tsc 7.1.2 --noEmit
- `apps/app/node_modules/.bin/tsc -v` -> `Version 7.1.2`.
- Default config (moduleSuffixes [".web",".native",""]): `tsc --noEmit` -> exit 0, 0 errors. Checked via `--listFilesOnly`: Select.web.tsx and vault.web.ts are picked up.
- tsconfig.native.json (extends + moduleSuffixes [".native",""]): exit 0, 0 errors; the list has Select.native.tsx and vault.native.ts (instead of Select.web.tsx).
- apps/desktop `tsc --noEmit` -> exit 0.
- There are no real type errors, no code changes were needed.

## 2. Export
- `CI=1 npx expo export -p web --output-dir dist-web` -> OK, 7 bundles (entry 1.1MB), 4s.
- `npx expo export -p ios --output-dir dist-ios` -> OK, Hermes `entry-*.hbc` 2.5MB, 8s.

## 3. expo start smoke
- `npx expo start --web --port 8197`; curl /send -> 200; Playwright: the "Send" page with all fields (Recipient, Amount, Asset combobox QSP, Send button), console 0 errors / 0 warnings.
- Additionally: `app.config.ts` (TypeScript config) loads: `npx expo config --json` -> name from the ts config. Expo 58 (`@expo/require-utils` typescript.js) has an explicit branch for the TS 7.1 API (`typescript/sync`, `API.transpileModule`) - that is, support is there out of the box.
- Note: `require('typescript')` in TS 7 returns only `version`/`versionMajorMinor`; the old JS API (createProgram, transpileModule) is gone. This is the key to all of items 7-8.

## 4. expo-doctor (expo-doctor@1.21.9)
Before: `17/20 checks passed`. On TypeScript:
```
✖ Check that packages match versions required by installed Expo SDK
❗ Major version mismatches
package     expected  found
typescript  ~6.0.3    7.1.2
```
The other 2 failures are not about TS (.expo not in gitignore; native folders + prebuild fields in app.json).
Workaround: in apps/app/package.json `"expo": {"install": {"exclude": ["typescript"]}}` -> doctor `18/20` (the TS complaint disappeared), `npx expo install --check` -> "Skipped checking dependencies: typescript ... Dependencies are up to date".

## 5. Typed routes
`experiments.typedRoutes: true`. Deleted `.expo/types`, started the dev server -> `.expo/types/router.d.ts` was regenerated, byte-for-byte as before (diff empty), contains "/send". Check: a temporary file `<Link href="/nope-route">` -> tsc 7 error TS2322 (route union), `/send` is OK. Works.

## 6. Without a global override / pnpm
Overrides were not used at all. One pnpm-lock.yaml at the root, `typescript@7.1.2` is the only version in the lock (`pnpm ls -r --depth Infinity typescript`: 7.1.2 everywhere; `pnpm why`: "Found 1 version of typescript"). The peers of the expo packages (`@expo/require-utils`: `typescript ^5 || ^6 || ^7`, `2g`: `>=5.8.0`) accept 7. The only things that broke: (a) expo-doctor/`expo install --check` (fixed by exclude), (b) `pnpm peers check`: the only complaint is `@react-native/metro-config` 0.89.1 vs 0.88.2 - not about TS, it was also present in the original spike. Exact versions: typescript "7.1.2" without a caret in every package.json.

## 7. Linting
### typescript-eslint 8.76.0 (latest) + eslint 10.17.0
- Variants A/B/C: only typescript@7.1.2 -> eslint fails while loading the config (even without type-aware and with `projectService.EXPERIMENTAL_backend: 'tsgo'`):
  `Error: typescript-eslint does not support TS 7.0. ... See also .../issues/10940 for tracking typescript-eslint's support for TS >=7.1`. Peer: `typescript >=4.8.4 <6.1.0` (`pnpm peers check` -> unmet peer).
- Variant D (documented side-by-side): `typescript@6.0.3` + `@typescript/native@npm:typescript@7.1.2` + `parserOptions.projectService: { EXPERIMENTAL_backend: 'tsgo' }` -> eslint starts, `no-floating-promises` is caught. Nuances: (1) TS 6 must be installed as `typescript` - this violates the rule "TS >= 7.0.2 everywhere"; (2) I did not confirm that the tsgo process, not TS 6, was actually used (the result is identical to variant E on TS 6); (3) according to search: the backend is PR #12803, it does not support `parserOptions.project`/`programs`. Sources: github.com/typescript-eslint/typescript-eslint/issues/10940, the error message above.
- Conclusion: eslint with typescript-eslint cannot be run on pure TS 7.

### oxlint 1.98.0 + oxlint-tsgolint 7.1.2000 (latest stable)
`pnpm add -Dw oxlint@1.98.0 oxlint-tsgolint@7.1.2000`; `.oxlintrc.json` (plugins typescript, react; correctness=error + no-floating-promises, no-misused-promises, no-unnecessary-type-assertion).
- `oxlint <src dirs>` -> 0 findings.
- `oxlint --type-aware --tsconfig apps/app/tsconfig.json <src dirs>` -> works, ~1.1s, finds 5 real findings (send.tsx unbound-method x2, settings.tsx no-floating-promises and no-misused-promises, Select.web.tsx no-unnecessary-type-assertion).
- `--type-check` also works (duplicates tsc).
- Caution: without `ignorePatterns` for node_modules, oxlint follows workspace symlinks into node_modules; `**/node_modules/**` is needed.
- Conclusion: type-aware oxlint fully works on TS 7.1.2 without TS 6. There is no eslint plugin ecosystem (react-hooks, expo, etc. - only partially via jsPlugins; not checked).

## Jest (packages/core)
`jest@30.5.2 babel-jest@30.5.2 @babel/core@7.29.21 @babel/preset-env@7.29.20 @babel/preset-typescript@7.29.17 @types/jest @jest/globals`; `jest.config.cjs` (JS, not TS), `babel.config.cjs`. Test `src/sendForm.test.ts` (validate): `pnpm test` -> 2 passed, 1.0s. `tsc --noEmit` on the test with TS 7 -> exit 0.
Pitfalls: the latest stable Babel 8.1.x is not suitable - babel-jest 30 requires @babel/core 7 (peer); 7.29.x had to be pinned. A Jest TS config (jest.config.ts) would require ts-node/jiti - I did not use one. Vitest 5.1.2 was not tried.

## 8. The rule "TypeScript >= 7.0.2, including embedded compiler APIs" for this application
Facts from the lockfile (`ls node_modules/.pnpm | grep -iE '^(ts-|tsx|jiti|typescript|@typescript)'`): only `typescript@7.1.2` and `@typescript/typescript-darwin-arm64@7.1.2`; not a single TS < 7, and no ts-node/ts-jest/ts-morph. Babel (`@babel/plugin-transform-typescript`, preset-typescript) does not depend on the typescript package. Metro/expo packages do not bundle their own typescript; they use a peer (`typescript` as a peer of `@expo/require-utils`, `2g`) and work correctly with the TS 7.1 sync API.
Feasible for the current set: tsc, expo (export web/ios, start, typed routes, TS configs), jest+babel-jest, type-aware oxlint.
Tools that do NOT satisfy the rule (checked / by npm peer metadata as of 2026-12-20):
- typescript-eslint 8.76.0: fails on TS 7 (peer <6.1.0); works only with TS 6 alongside - a violation of the rule (checked).
- ts-jest 29.4.15: peer `typescript >=4.3 <7` (per npm metadata, not run).
- ts-morph 28.0.0: depends on `@ts-morph/common ~0.29.0`, which pulls in its own TS (an embedded compiler API on the old branch; per the metadata, I did not unpack the package contents) - incompatible with the rule.
- typedoc 0.28.20: peer TS 5.0-6.0.x.
- ts-node 10.9.2: peer `>=2.7`, but it uses the old JS API, non-working on TS 7 (not checked).
- Expo-doctor / `expo install --check` expect ~6.0.3 (fixed by `expo.install.exclude`). Need to keep in mind that Expo SDK 58 officially pins TS 6.0.x: this is a "major mismatch" by version, not a breakage.
Bottom line: the rule is feasible for the application if lint = oxlint (type-aware) rather than typescript-eslint, tests = jest+babel-jest (or vitest), and ts-morph/ts-jest/typedoc are not used.

## Risks
- Expo SDK 58 officially expects TS ~6.0.3; 7.1.2 works, but this is outside Expo's support matrix (needs exclude and taking responsibility for regressions).
- The old JS API is absent from `require('typescript')`: any custom scripts on the compiler API must be rewritten to `typescript/sync`/`async` (the API is marked unstable in 7.1).
- oxlint/tsgolint (version 7.1.2000) are young; oxlint's peer is `oxlint-tsgolint >=7.0.2008`.
- The iOS export test is only the Hermes bundle; native builds (Xcode/Gradle) with TS 7 were not run (TS does not take part in them, but not checked).
