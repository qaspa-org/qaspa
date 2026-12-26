# Tamagui SSR: historical evidence, 21 December 2026

This reconstructs an isolated prototype from the journals and sources of 21 December 2026. A dummy screen with Expo Router server output was checked, not a production deployment. The source dependencies were already in two separate pnpm stores and were wired in via links. No package installation or native build was performed. External browser requests were blocked. This document preserves facts and short portable excerpts, not a complete reproducible dependency package.

## Composition and preparation

Recorded versions: Expo 58.1.4, Expo Router 58.1.1, React and React DOM 19.3.0, React Native 0.88.2, React Native Web 0.21.4, Tamagui and `@tamagui/config` 3.3.3, TypeScript 7.1.2. The check was run in headless Chromium 161.0.8219.4. The test used an already prepared local Expo Router fixture and separately installed Tamagui packages. Transitive versions and the contents of the pnpm stores are not recorded here.

The screen is wrapped in `TamaguiProvider` with `createTamagui(defaultConfig)` from `@tamagui/config/v6` and the `light` theme. The router used Metro and `web.output = 'server'`. Because of the two dependency trees, Metro locally directed `react` and its submodules to a single React instance. Part of the module resolution code is preserved below.

```ts
const reactRoot = realpathSync(path.join(__dirname, 'node_modules/react'))
const oldResolve = defaults.resolver.resolveRequest
defaults.resolver.resolveRequest = (context: any, name: string, platform: string) => {
  if (name === 'react' || name.startsWith('react/')) name = reactRoot + name.slice(5)
  return oldResolve ? oldResolve(context, name, platform) : context.resolveRequest(context, name, platform)
}
```

Metro also watched both physical pnpm stores. Their specific local paths are not portable. This is the bench configuration, not proof that such a setup is needed in all projects. The first build without deduplication exported, but handling the SSR request failed with `Cannot read properties of null (reading 'useEffect')`. After the described React resolution, the tested request worked. This observation is consistent with a problem of multiple React instances in the bench, but is not by itself a diagnosis of an internal library defect.

After the dependencies were wired in, the commands were run from the bench root.

```sh
# run-env.sh sets CI=1, EXPO_NO_TELEMETRY=1, EXPO_OFFLINE=1,
# EXPO_NO_DOTENV=1 and local TMPDIR, EXPO_HOME, XDG_CACHE_HOME.
. ./run-env.sh
(cd apps/example
./node_modules/.bin/tsc --noEmit
WEB_OUTPUT=server ./node_modules/.bin/expo export -p web --max-workers 2 --output-dir "$MODE_ROOT/out/server")
# From the fixture root: local HTTP adapter and Playwright
node --experimental-strip-types check.mts
```

The server check read the raw HTML, opened the page without JS and with JS, then performed clicks. The no-JS variant used a separate browser page. Console errors, warnings and `pageerror` were collected on the page with JS. External requests of the latter were blocked. The selected text, a button press, a selection in Select and the computed button styles were compared. The identity of the DOM node before and after hydration was not measured. Interactivity by itself does not prove that the node was not replaced.

## Base screen and Select

The dummy string `Selected: Blue` was static and did not reflect the Select state. The initial Select variant used the controlled value `one`, items `one → QSP` and `two → Test token`, but did not set `renderValue`. In the raw HTML and with JS disabled, the visible Select showed `one`, not `QSP`. After enabling JS, selecting `Test token` worked. A button with a Tamagui `Button` changed `Count 0` to `Count 1`. No page errors or warnings were recorded in this scenario.

Without JS, the computed button background was `rgb(236, 234, 238)`, size `1280 × 38` CSS pixels, `display: flex`, `visibility: visible`. After JS started, the same values were recorded. This is a measurement of the bench's specific window, not a universal style requirement.

## Variant with renderValue

In the same controlled Select, values were explicitly mapped to visible labels.

```tsx
const [item, setItem] = useState('one')
<Select
  value={item}
  onValueChange={setItem}
  renderValue={(value) => value === 'one' ? 'QSP' : value === 'two' ? 'Test token' : value}
>
  <Select.Trigger aria-label="Asset"><Select.Value /></Select.Trigger>
  <Select.Content><Select.Viewport>
    <Select.Item value="one"><Select.ItemText>QSP</Select.ItemText></Select.Item>
    <Select.Item value="two"><Select.ItemText>Test token</Select.ItemText></Select.Item>
  </Select.Viewport></Select.Content>
</Select>
```

`tsc --noEmit` and the server export passed. The checks asserted that the raw HTML contains `QSP`, the Select without JS shows `QSP`, after JS starts it shows `QSP`, and selecting the second item changes the label to `Test token`. All assertions passed. The button click also worked; no page errors or warnings were recorded. The first attempt of this build was interrupted prematurely. The process state `U` by itself did not prove an I/O block. A subsequent single repeat completed successfully.

## Separate CSP diagnostic

For the same build, `Content-Security-Policy: default-src 'self'. Script-src 'self'. Style-src 'self'` was added to the HTTP response. The browser reported blocking of an inline script and inline styles. The no-errors check failed. Without JS the button became `inline-block`, with background `rgb(239, 239, 239)` and size about `62.6875 × 21` CSS pixels. Selecting `Test token` still worked in this scenario, but this does not mean the whole page is compatible with this CSP. The cause of the individual inline insertions was not isolated by component, and no CSP fix was tested.

## Checksums of the source artifacts

SHA-256 were taken before archiving, over the bytes of the original local bench. The artifacts themselves are not included in this document. They allow matching an instance of the evidence, but do not replace a lockfile or a reproducible build.

| Bench artifact | SHA-256 |
| --- | --- |
| `index-select-baseline.tsx` | `c27caa703f8fbe0ef60188acc6df7df31840791c3deae62734c0e7d1fa73a365` |
| `apps/example/app/index.tsx` with `renderValue` | `7506feac71c323bb2f81c1f37fc1dc992d3eaf9f9920df88f54c1d7a0b8fde17` |
| `check-select-baseline.log` | `b6bb1c7541896ac771d2f4051720e929087ae0851d1dfea02e4a4c416f8b0d2e` |
| `check-render-value.log` | `25a7f751736686748d5bc5b52671740964efcc8e0ffbfc79434471243062b066` |
| `check-csp.log` | `03a1f8c635d1a01752924a07b3a3be182a43be7de0818fc26cada38249812f05` |
