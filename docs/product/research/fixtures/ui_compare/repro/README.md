# Reproduce the isolated UI comparison

These are open research fixtures, **not a wallet or a production configuration**. The repository's root license applies to our fixture code. `rnr/registry/uniwind` contains copied third-party components under the separate MIT notice in `rnr/registry/LICENSE-MIT`; package dependencies have their own licenses. The exact registry source commit was not retained. Package manifests and lockfiles are snapshots from the dated experiments, not a recommendation to use old versions for a new release.

`materialize.mjs` creates a **new** directory and refuses an existing destination. It copies only fixture source, manifests and lockfiles: no node_modules, binaries, wallet data or secrets. Its target parent must exist and be outside this source tree. Valid candidates are `base`, `base-csp`, `base-ssr`, `ark`, `ark-client`, `rnr`, `tamagui`, `tamagui-labelled` and `tamagui-focus`. The Base/Ark fixtures reproduce the limited Expo Router workspace and use small placeholder workspace packages only as lockfile importers; this is not the complete original shell application. `base-csp` adds the tested CSPProvider and its version-specific external CSS. `ark-client` uses the client-only Select and SSR title variant.

The runner includes the exact isolated Electron main and preload used in the experiments. The main includes an experimental vault bridge and writes only under the supplied isolated `SPIKE_USERDATA`; it must never handle real secrets. It does not register an OS protocol. The comparison creates and removes its own temporary Electron user-data directories under `TMPDIR`.

## Materialize and install

Use Node 26, pnpm 12.30.1, an existing external scratch directory with free space and a separate pnpm store. Check free space on both disks before building. For example, replace the paths below; no user home directory needs to be changed:

```sh
UI_FIXTURE=/absolute/path/to/docs/product/research/fixtures/ui_compare
SPIKE_ROOT=/absolute/path/to/external/scratch
SPIKE_STORE="$SPIKE_ROOT/pnpm-store"
mkdir -p "$SPIKE_ROOT/tmp" "$SPIKE_ROOT/cache" "$SPIKE_ROOT/expo-home"
export TMPDIR="$SPIKE_ROOT/tmp" XDG_CACHE_HOME="$SPIKE_ROOT/cache" EXPO_HOME="$SPIKE_ROOT/expo-home"
node "$UI_FIXTURE/repro/materialize.mjs" base-csp "$SPIKE_ROOT/base-csp"
```

For Base/Ark, install the workspace and then link the selected adapter. The materializer explicitly denies the unneeded `@parcel/watcher` lifecycle script in the disposable workspace; this is a reproducibility adjustment, not the historical workspace policy. For `ark` or `ark-client`, install `ark-deps` as well before linking. The link helper refuses to replace a different existing path.

```sh
SPIKE_DIR="$SPIKE_ROOT/base-csp"
pnpm --dir "$SPIKE_DIR/shell" install --frozen-lockfile --store-dir "$SPIKE_STORE"
# Only for ark or ark-client:
# pnpm --dir "$SPIKE_DIR/ark-deps" install --frozen-lockfile --store-dir "$SPIKE_STORE"
node "$SPIKE_DIR/link-workspace.mjs"
```

For `rnr` or a `tamagui*` candidate, install `pnpm --dir "$SPIKE_DIR/app" install --frozen-lockfile --store-dir "$SPIKE_STORE"` instead; no workspace link is needed. Frozen installs may still consult the registry for pnpm's supply-chain metadata. For the runner, `cd "$SPIKE_DIR/runner" && npm_config_cache="$SPIKE_ROOT/npm-cache" npm ci --ignore-scripts --no-audit --no-fund`. This does **not** download or prepare Electron: supply a separately provisioned Electron 45.8.2 executable through `SPIKE_ELECTRON_EXECUTABLE` for Electron tests. Provision Playwright's matching Chromium separately, e.g. with `PLAYWRIGHT_BROWSERS_PATH="$SPIKE_ROOT/browsers" npx playwright install chromium` from the runner. These downloads require network access and platform prerequisites.

## Build and compare

For Base/Ark, from `"$SPIKE_DIR/shell/apps/app"` run:

```sh
EXPO_OFFLINE=1 node node_modules/expo/bin/cli export -p web --output-dir "$SPIKE_DIR/dist-web"
node "$SPIKE_DIR/runner/ts_wallet_externalize_expo_reset.mjs" "$SPIKE_DIR/dist-web"
SPIKE_WEB_ROOT="$SPIKE_DIR/dist-web" PLAYWRIGHT_BROWSERS_PATH="$SPIKE_ROOT/browsers" node "$SPIKE_DIR/runner/ts_wallet_compare_check.mjs"
```

For RNR/Tamagui, run the export from `"$SPIKE_DIR/app"` with the same output and runner commands. Web typecheck for these two uses `node node_modules/typescript/bin/tsc --noEmit -p tsconfig.compare-web.json`; `skipLibCheck` is retained from the original snapshots. For Electron, add `SPIKE_MAIN="$SPIKE_DIR/runner/main.js"`, `SPIKE_ELECTRON_EXECUTABLE=/absolute/path/to/electron-45.8.2` and, when needed, `SPIKE_SHOW_WINDOW=1`. On a headless Linux host run inside an isolated `xvfb-run -a` and use the platform's supported sandbox setup. The script rejects a main that registers an OS protocol and blocks external HTTP(S) during the Electron run.

The canonical comparison intentionally exits nonzero on any recorded axe violation, CSP event or failed assertion. In the verified reproduction, Base/Ark still report `region`, RNR fails its role-dependent steps, and Tamagui's baseline CSP blocks styles. Do not interpret exit 1 as an infrastructure failure without inspecting the JSON. The hash and focus generators copied to the runner create explicitly **different diagnostic policies or assertions**; see the [comparison report](../../../QASPA_TS_WALLET_UNIVERSAL_UI_DECISION_PREPARATION_2026-12-21.md) and `../README.md` before using them.

## Separate SSR probe

Only use public synthetic values. Keep the Electron SPA export above separate. From an `ark-client` or `base-ssr` fixture's `shell/apps/app`, export to the project's own `dist` directory so Expo can resolve its project root:

```sh
SPIKE_WEB_OUTPUT=server EXPO_OFFLINE=1 node node_modules/expo/bin/cli export -p web --output-dir "$PWD/dist"
SPIKE_BIND_PORT=18792 SPIKE_WEB_OUTPUT=server node -r "$SPIKE_DIR/runner/ts_wallet_expo_loopback.cjs" node_modules/expo/bin/cli serve --port 18792
```

In another terminal verify that port 18792 listens only on `127.0.0.1`, then run `SPIKE_SSR_URL=http://127.0.0.1:18792 PLAYWRIGHT_BROWSERS_PATH="$SPIKE_ROOT/browsers" node "$SPIKE_DIR/runner/ts_wallet_compare_ssr_check.mjs"`. Stop the server afterwards. The test also runs a strict-CSP negative case that is expected to expose inline blocks; it does not prove SSR/CSP compatibility.
