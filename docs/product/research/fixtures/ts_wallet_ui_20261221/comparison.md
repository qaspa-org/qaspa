# UI comparison journal. From a small example to an identical screen

21 December 2026. Appendix to the [history of the choice](../../QASPA_TS_WALLET_UNIVERSAL_UI_HISTORY_2026-12-21.md). It preserves information from several independent experiments. The questions and the reasons for changing the decision are moved to the main record. All on-screen data is test data. "Passed" in a cell refers only to that step.

## 1. Experiment set and priority of results

| Label | Implementation in the experiment | Versions and clarifications |
| --- | --- | --- |
| A1 | Own API on top of Base UI on web | 1.10.0. Separately the stock variant and the variant with extracted rules |
| A2 | The same API on top of Ark UI / Zag | 5.40.3 / Select and Dialog machines 1.49.2. Separately a variant with deferred mounting |
| B | React Native Reusables from the official Uniwind registry, RN Primitives | Uniwind 1.14.1, Select and Dialog 1.5.2, Radix Select 2.5.1 in the verified web dependency. Registry source of 21 December. The ARIA patch experiment separately |
| C | Tamagui | 3.3.3. Experiments with the standard theme used the `@tamagui/config/v6` configuration. The digit 6 in the path is not the version of the package itself |

The common comparison environment is Expo 58.1.4, React 19.3.0, RN 0.88.2, RNW 0.21.4, TypeScript 7.1.2, Chromium 161.0.8219.4, Playwright 1.66.1, axe 4.14.1, Electron 45.8.2, macOS arm64. Additional Linux x86_64 checks are stated separately. Checks of mobile JS exports and separate experiments with Expo Router must not be equated with this run.

The order of data interpretation matters more than the date. For the question "which variant passed the keyboard sequence" there is an identical test. For the question "why is the ID visible before JS" there is a separate server export. For "can a control be styled from one's own JSON" there is a separate theme test. A general answer "all checks are green" cannot be obtained for any variant.

## 2. Identical screen and reproducible scenario

In disposable Expo copies, a common `Screen.tsx` was wired to four implementations behind Select and Dialog. The same public props, 20 options, a disabled Select, a field with an error, a regular Dialog with a nested Select, themes. The library variants are not styled completely identically. This is especially important when analyzing contrast and the accessible name of buttons.

1. Export a production web SPA, move the Expo reset into the same external CSS. For HTTP and local `app://qaspa`, enable a policy with `script-src 'self'`, `style-src 'self'` and the hash of the empty RNW style. In Electron, block external HTTP(S), check direct opening of `/compare` and reload. Do not register a system scheme handler in the test application.
2. Repeat at width and height 1280×800, 390×844 and 667×320. Register page and CSP errors before loading, check loading of the RNW rules, visibility and horizontal overflow. Do not hide the state of open portals from axe.
3. Find elements by the expected role and accessible label. Check the initial caption and disabled. Open the list, wait for focus to move, select with the keyboard, check the visible label and a single callback. Open again, cancel, check that the selection is unchanged.
4. Open the Dialog, check accessibility and focus, Tab and Shift+Tab, open the nested Select, cancel it first, then the Dialog. Check focus return. Check themes. On an early stop, record the steps not passed separately.
5. For diagnostics, change only one condition. A change of locator, adapter version, window mode, a dependency patch or a different policy means a separate run. The negative control must detect the deliberate removal of a permission.

### Main results

| Check | A1 Base | A2 Ark | B Reusables | C Tamagui |
| --- | --- | --- | --- | --- |
| Route and reload in Electron | Passed | Passed | Passed | Passed |
| Expected combobox, disabled, value | Passed | Passed | Role button, common scenario stopped | Passed |
| Selection, cancel, callback, keyboard web | Passed | Passed | Not reached under the common method | Passed at three sizes |
| Dialog, nested list, two Escapes, Tab and focus return in Chromium | Passed | Passed | Not reached, separate diagnostics below | Passed at three sizes |
| The same sequence in Electron | Passed | Passed | Not reached | Stopped at the initial Dialog focus at three sizes |
| axe on web | 0 at start and in the Dialog. The open Select gave `region` | Same as A1 | In diagnostics `aria-allowed-attr` and other findings | 0 at start. In the list `region`, in the Dialog `label-content-name-mismatch` on the close button |
| `style-src-elem` events per size | 1 stock, 0 after the fix | 0 | 1 before the early stop, 2 in the separate Dialog check | 5 on web and 5 in Electron |
| What remains | Audit of the moved CSS and portals | SSR position problem, portals | Role fix, nested list operation, full sequence | Focus in Electron, CSS origin, accessible name of the close button and portals |

In the preserved main runs, no page JS errors or external Electron HTTP(S) requests were recorded. However, because of CSP and/or axe findings, the overall result was not successful. B's incomplete counter must not be used as an advantage over C. For A1/A2, on the open Select a moderate `region` problem of the portal outside a landmark was noted. Visibility of one row in the window does not guarantee accessibility of all 20 options.

### The reason C stops in Electron is still unknown

During the `initial focus must be inside dialog` check, the open Dialog was found first. After axe, a single synchronous check `dialog.contains(document.activeElement)` returned false. There is no time sequence of `focusin`, no `document.hasFocus()` check and no confirmation of `BrowserWindow.isFocused()`. A log name marked visible does not by itself prove window activation. The wrapper has a controlled modal, Trigger, Portal, Overlay, Content; separate initial focus is not configured.

After this error, the remaining checks inside the Dialog step were not performed. The step handler moved on to the next check with a potentially open overlay. The subsequent theme timeout cannot be considered independent evidence that themes are broken. A separate diagnostic ended with the application exiting without establishing the focus position. It is necessary to measure the actual node and its change from the moment of opening, repeat without the preceding Select, then check with correctly loaded styles. On web, without this stop, the same sequence inside the dialog completed.

### What to repeat for B

In the `@rn-primitives/select` 1.5.2 under consideration, the web Trigger dropped the incoming role and set `button` on the child Pressable. The installed Radix added `aria-autocomplete="none"`. Together this gave a critical `aria-allowed-attr`. In a separate diagnostic with a button locator, one size passed selection; on two, the sequence did not match the expected one. In a separate dialog, after clicking the nested trigger the test got no accessible options. After 500 ms there was also no listbox or option in the DOM. There is not enough data to separate the contributions of the wrapper, the portals and the vendor.

On a simpler Linux bench, an experimental role replacement in the web dependency was checked. `combobox` removed this particular violation at three sizes and the `aria-input-field-name` finding. In the open Select `aria-hidden-focus` remained, in the Dialog `color-contrast`. Landmark problems were also noted. Keyboard selection worked before and after. After a new offline install from the previous lockfile, the original `button` returned. A durable solution will require a supported fix, a versioned patch or an own implementation, and a check in an identical full scenario.

### A later repeat of B with the fixed role on the full screen

On a separate Linux x86_64 copy, the role fix was also checked on the common screen in Chromium and a shown Electron window under Xvfb. At start the test was able to find the disabled combobox. The previous role and trigger label match violations disappeared in this state. In the open list, `aria-hidden-focus` and document structure findings remained. Contrast findings were recorded for the button of the own wrapper.

With the original policy, 4 to 6 style events per size were recorded. Allowing two known exact hashes led to zero events in the check at all three sizes on web and Electron. At the same time, the keyboard sequence passed at two of three sizes on web and at none in Electron. In both environments the nested list failed the check. After opening the Dialog in isolation, clicking the nested trigger gave no accessible option within 5 seconds. The cause is not localized. Even a successful fix of the role and styles left substantial work for B.

## 3. Why early screenshots and counts differed

The first B/C variants in Chromium at 1280×800 and 390×844 included a simple selection of the second option and a regular non-payment dialog. After an explicit wait for focus, the keyboard worked in both; no horizontal overflow or page errors were observed. For C, on the closed dialog axe found no violations. For B the critical role error remained. The first findings about the heading, landmark and selected value caption required fixes to the examples themselves.

For B, CLI 0.7.1 did not complete the installation. The button, input, select and dialog components were taken directly from the registry. The deprecated `baseUrl` was removed, Uniwind types and a CSS declaration were added, and the unused `placeholderClassName` property was removed from the copy of Input. Tamagui dependencies remained in the bench copy. For C, a peer conflict for Metro had to be resolved. Preparing B/C for the common web screen required `moduleSuffixes: [".web", ""]`, a CSS declaration and `skipLibCheck`. These details affect reproducibility and the comparison of dependency size.

### Style policy

- **Early B/C.** In the same isolated Electron, after moving the Expo reset out and allowing the empty RNW style, C got 2 blocks at load, B got 2 after Select and 1 more after Dialog. In C, `.t_unmounted` and `[data-select-viewport]` were observed, in B `[data-radix-select-viewport]` and `.with-scroll-bars-hidden`. The selector name helps localize the source without by itself establishing the package and the effect.
- **Repeat of the same exports.** Only exact hashes of the actual CSS were added. In C, two sheets with 182 and 2 rules appeared. At all three sizes, pointer selection and two Dialog cycles worked in both with no new CSP events. When the allowed hash was deliberately replaced, the expected block appeared in both cases and interactions kept working. The negative control test completed successfully precisely because the block appeared. axe was not run in it.
- **Limit of carry-over.** The scroll lock CSS may contain a computed `padding-right` value. The environment, an update or a different scrollbar width may change the bytes. Tamagui's web SelectViewport in this version created a style when scrolling was enabled. Disabling scrolling changes the UX. Radix Viewport, in the studied source, has a path for passing a nonce; the copy used did not set it. Both ideas require a separate run. The hashes of the early examples cannot be mechanically applied to the five events of the new C.
- **A1.** 376 bytes of `.base-ui-disable-scrollbar` and `.base-ui-scroll-area-content` rules were blocked. The `CSPProvider disableStyleElements` variant with an external file of these rules preserved the verified actions. The actual loading of the file was also checked. On update, the original rules need to be compared. Disabling injection by itself does not supply them.
- **A2.** In the standard SPA profile with the empty style there were 323 RNW rules. When the empty style hash was removed, a `style-src-elem` appeared and there were zero active RNW rules. An empty allowed element can be modified through CSSOM. This is an important limitation on interpretation.
- **C, extended profile.** Repeat with the same controls, themes, a visible Electron and the actual CSS of each of the five events. Do not assume that five events have five unique sources. Reproducing the initial focus matters both with delivered CSS and with the original policy.

### Weight estimate for A1/A2 only

The metric is the sum of the sizes of all separately gzip-compressed JS and CSS files on disk, including chunks that might never be loaded. The control contains a screen with the same CSS but does not implement the Select/Dialog behavior.

| Variant | JS, bytes | CSS, bytes | JS difference from control |
| --- | ---: | ---: | ---: |
| Control | 308 910 | 923 | 0 |
| Base UI | 394 902 | 923 | +85 992 |
| Base UI with extracted CSS | 395 432 | 1 096 | +86 522 |
| Ark UI | 383 140 | 923 | +74 230 |

This is a description of a specific build. Ranking startup time, application weight or rendering speed by such a table would be a mistake. There is no common weight comparison with B and C.

## 4. Separate server profile

| Check | A1 Base | A2 Ark | C Tamagui |
| --- | --- | --- | --- |
| Before JS | Both test requests returned the selected label; no accessible name was found in the original wrapper | A label for both requests; the accessible name was found before JS | In a separate example `one` was displayed instead of QSP |
| Adapter adjustment | An explicit `aria-label` restored lookup by name, selection and a single callback | After JS the original name disappeared. With an explicit name the lookup was restored; the item ended up outside the window with y=−639. `lazyMount` and `unmountOnExit` did not fix this | `renderValue` restored QSP before and after JS; selecting Test token worked |
| Strict policy in the server experiment | 3 blocks of style elements, 11 attributes, 1 script element | 2, 11, 1 respectively for the adapted variant | In a separate mode, the inline script and styles are blocked. The button without JS changed from 1280×38 to 62.6875×21 CSS px |

A1 and A2 were checked on two synthetic requests. Both HTMLs had the built-in Expo bootstrap `globalThis.__EXPO_ROUTER_HYDRATE__=true`. If it is blocked, a click and the absence of React errors do not prove successful hydration. The C check differed in screen and policy, so event counts were not matched against A. For B no equivalent SSR result has been established. For details on C see the [separate experiment](tamagui-ssr.md).

The A2 positioning was reproduced on Linux. In the workaround variant, the server and the client's first render returned a disabled placeholder with a public label; after mounting, a working control appeared. Selection fired once. The price is an inactive state before JS and a possible node replacement. `region` remained on the open list. Strict CSP still gave 2, 8 and 1 blocks respectively. The variant in `single` passed the keyboard sequence in Chromium and a shown Electron window under Xvfb; with a hidden window, position and focus return violations were observed. The result of another adapter under Xvfb does not explain the cause of C's failure on macOS.

## 5. Phones

The first iOS Metro export of C revealed a missing `react-native-safe-area-context`, although TypeScript passed. After adding 5.11.1, both benches built iOS and Android JS. The first examples did not have the wiring required for the chosen scenario. Then C got `Adapt` and `Sheet`, B got `PortalHost`. Both fixed versions again passed type checking and an offline Metro export for both targets without Hermes bytecode. A repeated browser test at two sizes preserved basic interactivity and the ARIA finding for B. These were separate versions from the early CSP check.

The declaration resolution check showed that C's regular and native configurations use a common `types/index.d.ts`. For B the chain went through `dist/index.d.mts` to `dist/select.d.ts`; the separate `select.web.d.ts` was not selected. Types do not prove that the right runtime file is selected. An iOS start attempt was interrupted by lack of space while preparing Expo Go. Neither a launch of the new interface nor its failure due to the library itself can be considered confirmed.

## 6. Origin of the results

This is a recorded snapshot of intermediate materials of the parallel comparison. The names below identify the sources at the time of reading. They may later appear in the branch in a different revision. The contents of the original logs, builds, store, local paths and other working files are not included here. SHA-256 allows matching the exact bytes of an existing copy and does not replace the sources.

| File or result | SHA-256 |
| --- | --- |
| `QASPA_TS_WALLET_UNIVERSAL_UI_DECISION_PREPARATION_2026-12-21.md` | `0e37fc7a7679f390af2ce2df1fb6202d850461dd32800d8ac46f1b8121b178a6` |
| `QASPA_TS_WALLET_ARK_BASE_CSP_SSR_METHOD_2026-12-21.md` | `c74691de295ac8244ed7afde2ac36e1e077f6f1ad488167fd0b83a7a0924a926` |
| Common `ts_wallet_compare_check.mjs` | `38f8a4fceed4f6954fde31598136c3061a67550d4dceb2a196efb5ef8c78864d` |
| B Linux with patch, web / Electron with two hashes, per the comparison journal | `f8dfa0f8674852cc346087cb127cc2ea220c10d1f0bcddce0efe783af0ca5f65` / `d760d15c202b2c23d76446fe086e0a9acfa5bd3a246cf93b0cca18b6951b48e8` |
| B web | `937b506af72353501961f079cea31295b8f4e5d804766cddc1f03571fee024fa` |
| C web | `d8b7224bd3818208c331838352eeee48529338e2e8e33cdad2f8f889937c0106` |
| B Electron | `2e92ba0feb8a26ba977c9e111dd06bc5521229bdc0e8d9d2727ea4d5f1eeb75c` |
| C Electron with a shown window | `0b298708742bd8d8fda49b619b2f72a59f605f86fa6cf0fdb3c80f7d19b36e3e` |
| C after Adapt, iOS / Android JS | `498da68fb635b3a07fb0c66dc67c69071a054f5125f3598e1c050c9bba191694` / `ffc507d997952417c7da050718e5cb128751f85a0f48c9e97fa6e16e3d9501bd` |
| B after PortalHost, iOS / Android JS | `4addf10b5c235b808125f49878325517268698d0c8038784dd901cad5c47b371` / `44c504192233af8aaab3679e7ffc24fbc7205bdd51d07a55a5293794636a0838` |

The two hashes above of `QASPA_TS_WALLET_ARK_BASE_CSP_SSR_METHOD_2026-12-21.md` and `ts_wallet_compare_check.mjs` are of the files as they were used in the run, before their translation into English (commit `25c42893`).

Return to the [practical recommendation and revisit conditions](../../QASPA_TS_WALLET_UNIVERSAL_UI_HISTORY_2026-12-21.md).
