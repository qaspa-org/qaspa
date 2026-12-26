# Method: Ark UI, Base UI, CSP and SSR

Date: 21 December 2026. A working method for a comparative spike at the owner's direction; this is not a library choice and not a normative requirement for the protocol or wallet. Results: [comparison report](QASPA_TS_WALLET_UNIVERSAL_UI_DECISION_PREPARATION_2026-12-21.md). Wallet implementation, payment confirmation, secrets and real funds are not part of the spike.

## Variants compared

- A control shell without Ark and Base, then **A1: Base UI** and **A2: Ark UI + stock Zag**. These are equal variants of the web adapter to a shared React Native UI. B: React Native Reusables and C: Tamagui remain in the comparison, with notes on non-matching coverage.
- Versions of Expo, React, RNW, TypeScript, Electron, Playwright and axe, data, themes, fonts, tokens, build and scenarios are the same. Record versions, peer dependencies, hashes and production JS/CSS gzip relative to an empty shell. Study the current stable versions; keep Base UI 1.10.0 as a reproducible control. Build the variants separately without the other candidate's dependencies in the bundle.
- Our own branded look and an identical public API matter more than imitating system UI. Each component lives in its own folder. The common Select accepts `label`, `value`, `options`, `onChange`, `disabled`, an error; the common Dialog — opening, closing, title and content. Library types, events, collections and portals stay inside the adapters. A1/A2 use one native implementation and one native run.
- Before builds, check space on both disks; where possible direct own caches and temporary data to the external volume. Do not clean up other people's things. Do not register an OS protocol and do not change the product build. If resources are lacking, record the scenario that was not run.

## Identical screen and behavior

Two independent Selects, an amount field with an error, a long list, an ordinary Dialog with a nested Select; light and dark themes, a long Russian label, sizes 390×844, 1280×800 and 667×320, states with and without page scrolling. On load, check names, ID uniqueness, selected values, the field label, no horizontal overflow and reachability of buttons. Check keyboard and pointer: opening, selection and the event, Escape without change, disabled and reopening. Account for both real focus and `aria-activedescendant`.

In the Dialog, check the initial focus, Tab/Shift+Tab and the last item, locking of background scroll, the nested Select, sequential Escape for the list and the dialog, return of focus and restoration of scroll. Repeat after changing theme, sizes and scroll. Run Axe on the initial screen, the open Select, the Dialog and the field error; save the violations and check popup boundaries, computed styles and focus with assertions and screenshots. Do not count phone width emulation as a native run.

As part of the native run, check the common scenario on iOS and Android, including touches, system Back, large text, safe area and actually available VoiceOver/TalkBack. A branded bottom sheet is possible; an identical visual system does not require system styling.

## CSP: comparable conditions and negative controls

One enforcing header per document, separately for HTTP and `app://qaspa`; `script-src 'self'`, without `unsafe-inline` and `unsafe-eval`. The base `style-src 'self' 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU='` is an RNW control, not proof that the CSSOM is immutable. No extra permissions for one candidate in the base run. The test copy of the Electron main must be checked for absence of system protocol registration; do not run the original main.

Install the CSP listener before the document loads; save the phase, `effectiveDirective`, `disposition`, `blockedURI`, source, element and the available CSS hash, as well as page errors, active rules, styles and coordinates. First check the shell, then A1/A2 as shipped, then separately the supported settings. For Base UI, check `disableStyleElements` and supply the necessary rules with external CSS; for Ark, find out whether settings are needed. The mere presence of CSPProvider is not an advantage.

First determine the source and the lost effect; prefer supported settings and external CSS. Re-check the hash of unchanged CSS on a repeat build, both themes and a different scrollbar width. A separate SSR experiment with a fresh nonce on each response is acceptable; a constant nonce and automatic permission of all found styles are not acceptable. Negative control: remove the hash of the empty RNW style or block a separate harmless style; for CSS allowed by hash, check refusal after the text changes. In ordinary scenarios, unexpected CSP events or a wrong visual result must give a non-zero code; keep the other results. Code 0 from the old B/C scripts does not by itself prove CSP PASS.

## SSR and offline SPA

For Electron, keep and separately check the offline SPA `web.output: "single"`, a direct route and reload. Study SSR with a separate Expo Router SDK 58 build with `web.output: "server"` and the same components, without server or Electron code in the common UI. First the shell, then A1/A2. Check meaningful HTML and the selected label before JS, hydration without mismatch, focus loss or a repeated `onChange`, then interactivity, styles and CSP. Record client-only areas, inline tags/attributes before and after hydration, and no state carry-over between two requests with different public dummy values.

During server import and the first render, do not access `window`, `document`, storage, Electron or the native bridge. The initial theme, locale, width and IDs must match between the server and the first client render; do not include private data, drafts or wallet state in HTML, loader, URL or cache. `useSyncExternalStore` requires a stable `getServerSnapshot`; the original spike `send.tsx` does not have it. Keep the private form client-side.

## Presenting the result

For the shell, A1, A2 and comparable B/C, state separately the platform, build, widget, state, events by directive, effect, accessibility, fixes, SSR and hydration. Distinguish PASS, FAIL, not run and environment blocker. Save commands, versions, hashes, logs, screenshots, gzip and, separately, the amount of code of adapters, styles, tests and copied components. First working order, accessibility and CSP, then maintenance cost and replaceability. Do not draw conclusions from different scenarios or from the number of supported frameworks.

Sources: [Expo SSR](https://docs.expo.dev/router/web/server-rendering/), [Expo web output](https://docs.expo.dev/versions/latest/config/app/#output), [React server snapshot](https://react.dev/reference/react/useSyncExternalStore#adding-support-for-server-rendering), [Base UI CSP](https://base-ui.com/react/utils/csp-provider), [Ark Select](https://ark-ui.com/docs/components/select), [Ark Dialog](https://ark-ui.com/docs/components/dialog), [MDN style-src-attr](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/style-src-attr), [style-src-elem](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/style-src-elem).
