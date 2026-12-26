# Isolating declaration errors

Results and limits are in the [summary](../../../QASPA_TS_WALLET_UI_QUALIFICATION_RESULTS_2026-12-21.md). This is not a fix of the template. A snapshot of the original lock is preserved as `template-pnpm-lock.yaml`; do not change the template itself or its files.

On Linux x86_64, Node 26.12.1 and pnpm 11.28.10 were used. Get the official version with `npm pack expo-template-blank-typescript@58.0.40` and unpack it into an empty `<scratch>/expo-clean`. It is licensed 0BSD. Each `profiles/` directory preserves the actual `package.json` and a separate lock. `profiles.ts` generates variants from the original `expo-clean`; the original template already sets Expo 58.1.4, React 19.3.0, RN 0.88.2 and TS 6.0.3. `router` adds Router and its needed peer packages, `web` adds React DOM and RN Web, `tamagui` adds Tamagui and config, the `*-types` variants add the real `@types/react-dom`. `ts7` changes only TypeScript. Their `probe.ts` adds an explicit import of the corresponding layer: the counts show the errors of the whole resulting combination, not the mathematical difference of package defects.

In each independent folder, perform the initial installation without lifecycle scripts, then repeat frozen offline with a separate store and preserve the lock:

```sh
pnpm install --ignore-scripts --store-dir "$SPIKE_STORE"
pnpm install --frozen-lockfile --offline --ignore-scripts --store-dir "$SPIKE_STORE"
pnpm exec tsc --noEmit --skipLibCheck false --lib ESNext --pretty false
pnpm exec tsc --noEmit --skipLibCheck false --lib ESNext,DOM --pretty false
pnpm exec tsc --noEmit --pretty false
```

The last run uses `skipLibCheck` from Expo. The native-like `lib ESNext` is a diagnostic control, not evidence of a working native application. The errors and lockfiles of these runs are in `logs/` and `profiles/`. For a real snapshot of the template, first perform a frozen install and `pnpm build`, then the command from §9. Without a preliminary build of its internal packages, four additional errors of resolving them are observed, preserved separately.
