# Archive of RN Web and web build mode checks

21 December 2026. Research benches with fictitious data. This is an archive of checks already performed, not a new execution or a library decision. Snapshot of the layout check: PR #133 `512e4f5d0`, master `d3bfb8c65`. The source artifacts are not included separately. The checksums below identify the files used, and the excerpts and results are given here.

## RN Web layout and interaction

The preserved web export of the spike was checked with isolated Chromium 161.0.8219.4 and Playwright 1.66.1. Local files were substituted for a synthetic HTTPS address. Other requests were blocked; `index.html` was served to application routes. The test set a CSP without `unsafe-inline`, with the hash of an empty string for styles. TypeScript 7.1.2 and Node 26.15.1 were used to check the test. The demo send status was set by a timer: no wallet, network or signing was involved.

| Size, CSS px | Observation |
| --- | --- |
| 1280×800, 390×844, 320×568 | Tab, selecting Test token via Enter/arrow and focus return worked. After entering `1.5`, a demo status appeared. Settings, Back and reload of `/send` worked. |
| 667×320 | Navigation started at y=269, the button occupied y=299–341 and remained partially visible after scrolling. |
| 390×400 | Bottom navigation y=349–400 overlapped the status y=357–373. |
| 1024×320 | Side navigation. Button y=315–357, only 5 px visible after scrolling. |

At all six sizes, `nav`, `main`, `h1`, links, fields and buttons were found. There was no horizontal overflow, the RNW table contained 332 rules. The log had no page errors or CSP violation events. Entering `1,5` gave `Invalid amount`. The error field lacked `aria-invalid`, `aria-describedby`, `aria-errormessage`, although the error text had the `alert` role. The overall test exited with code 1 because of these findings and overlaps. This is not a screen reader check.

The original type check command used the installed bench dependencies: `node node_modules/typescript/bin/tsc --ignoreConfig --noEmit --strict --target es2023 --module nodenext --types node --skipLibCheck actual.mts`, then `node actual.mts`. Reproduction requires the original test, the preserved export and compatible dependencies. They are not supplied here. This is one browser and one build: real site headers, Electron `app://`, WebKit, Gecko, a mobile keyboard and screen readers were not checked.

## Isolated SSR snapshot

The `ssr-store-check.mjs` diagnostic used React 19.3.0 and Node 26.15.1, the controller and source of the preserved spike. It checked that the preserved call has two arguments, then compared two variants using `renderToString`.

```tsx
// Original path
React.useSyncExternalStore(c.subscribe, c.getState)
// Diagnostic variant with a public initial state
React.useSyncExternalStore(c.subscribe, c.getState, () => initialPublicState)
```

The first variant threw the expected error about `getServerSnapshot`. The second returned `<span>editing</span>`. The command on the original bench: `node ssr-store-check.mjs <spike-app-directory>`. This isolated React DOM test does not check Expo Router SSR, hydration, multi-user isolation or private state.

## Three Expo web modes

One set of routes and one RN component were exported with `WEB_OUTPUT=single`, `static`, `server`. Versions: Expo 58.1.4, Expo Router 58.1.1, expo-server 58.1.2, React 19.3.0, RN 0.88.2, RNW 0.21.4, TypeScript 7.1.2, Node 26.15.1, Playwright 1.66.1 and Chromium 161.0.8219.4. Type checking passed.

The profile selection and static generation parameters are preserved from the configuration and the route.

```tsx
const output = process.env.WEB_OUTPUT ?? 'single'
if (output !== 'single' && output !== 'static' && output !== 'server')
  throw new Error('WEB_OUTPUT must be single, static or server')
// ExpoConfig: web: { bundler: 'metro', output }
export async function generateStaticParams() { return [{ slug: 'blue' }] }
// The screen passes slug to the shared PublicCard; the button increments a counter.
```

| Direct request | single | static | server |
| --- | --- | --- | --- |
| `/catalog/blue` | 200, the value appears after JS | 200, the value in the initial HTML | 200, the value in the initial HTML |
| `/catalog/red` | 200, the value appears after JS | 404 when files are served directly | 200, the value in the initial HTML |

With `single`, the check server substituted the SPA shell. With `static`, it looked for the specific file with no fallback. Expo also created a literal `catalog/[slug].html` with `Example item [slug]`, but no file for red. With `server`, `expo-server/adapter/http` was used and assets were served separately. Other hosting variants were not checked.

All five expected HTTP 200 passed direct opening, reload and a counter change 0→1 in Chromium at 390×844, with no recorded page, console or hydration errors. The commands of the original project: `sh build.sh`, then `. ./run-env.sh` and `node check.mts`; `build.sh` ran `tsc --noEmit` and for each mode `WEB_OUTPUT="$mode" expo export -p web --max-workers 2 --output-dir <mode-directory>`. The original bench and its dependencies are required. This archive is not by itself an executable project. The check did not include third-party UI libraries, CSP, Electron, mobile, real APIs or a wallet.

## SHA-256 of the original evidence

The names below denote files of the original research set, not links to attached files. The hashes are computed over the preserved original bytes.

| Source | SHA-256 |
| --- | --- |
| layout README.md | `ab92b1a8ab628f7ffc1faabf1d206303d816a488486ab0a097178d04be6f766c` |
| actual.mts | `1a72511cb3aeec4bd7c70ae15304d5ee4fefce4786fa9bf44b8c6bfec8bc1845` |
| run.log | `7e010c25f9691e8c14804b3e97de630e93b12fa36fa1f555d1388d79a784a7ab` |
| ssr-store-check.mjs | `059eae9c950458b2d050f9348d751a52226868dd8077113224a55a6418465a23` |
| web-modes/README.md | `406b9cfc3b53aa3c68496d44b59726aa3d97110f54a8e49f0b37b89b9a1e9de3` |
| web-modes/check.mts | `f26bcf73aebed6dfc38c0db325be8d124f98d70dfaab9b0c46c8a36bde1b5467` |
| web-modes app.config.ts | `4c42a5362ba38f7c8f5d1cb16ce7c48ed138c3b01e34438e6ae5f2ea199578db` |
| web-modes route `[slug].tsx` | `3d277759d86a406f969277d7177efca346147db40785c228ff2d58aa936d7c60` |
| web-modes PublicCard.tsx | `f64c283b8d01945a418498a57cab0605b52395fe941df5b0a4c897ce961175db` |
| web-modes build.sh | `10c07c0108cee440d8093c69e6aea108f56f70166d6cea6b3f256f2825ac8b6e` |
| web-modes logs/check.log | `8f5d7d62549f9caa19531416b2b8fa6011bf78f9d38768bd8366ccb27acb4802` |
| Lockfile of the original shell per the comparison journal | `3ef89dcebd3344494f01233359b73d63e1dd01cb41e85719bfd422af170bef67` |
