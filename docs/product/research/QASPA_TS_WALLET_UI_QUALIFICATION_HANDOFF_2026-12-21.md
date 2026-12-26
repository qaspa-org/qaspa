# Task for the agent. Checking Tamagui v3 for a shared frontend

Current results and open items: [qualification index](QASPA_TS_WALLET_UI_QUALIFICATION_RESULTS_2026-12-21.md).

21 December 2026. Continue the isolated experiments. The owner's first candidate is styled Tamagui components with their own theme. Establish which components and platforms can be supported, where a different adapter is needed and what can be moved into a shared library. A negative result is an acceptable outcome. Wallet implementation, package publication, changes to external repositories, payment operations and network experiments are not started here.

## 0. Check the work already done

1. Start with the [decision history](QASPA_TS_WALLET_UNIVERSAL_UI_HISTORY_2026-12-21.md), the [variant log](fixtures/ts_wallet_ui_20261221/comparison.md), [SSR](fixtures/ts_wallet_ui_20261221/tamagui-ssr.md), [themes](fixtures/ts_wallet_ui_20261221/tamagui-theme.md), [layouts](fixtures/ts_wallet_ui_20261221/web-modes.md). Archive base `f95d7d4b8a7252bbd3acb523d8b75bd2fdd7d547`.
2. In the working copy, read the newer `QASPA_TS_WALLET_UNIVERSAL_UI_DECISION_PREPARATION_2026-12-21.md`, `QASPA_TS_WALLET_ARK_BASE_CSP_SSR_METHOD_2026-12-21.md` and `fixtures/ui_compare/README.md`. Some of the files were still only in the working tree when this task was prepared. SHA-256 of the report that was read: `8f6c64fd609ab8e0618a2bc4552e9e311019f01058e70830133ea769292fb484`. If the version is different, record the difference and use the newer confirmed results. Do not declare a reconstruction to be a repeat of the original build.
3. Keep the original failures and scripts. Write a new author harness in TypeScript, with type checking. Do not repeat the whole library selection. A1 is Base UI, A2 is Ark/Zag, B is Reusables with RN Primitives, C is Tamagui.
4. Check free space, target OSes, active processes and versions before builds. Use separate temporary directories, test profiles, loopback and synthetic data. Do not take over other people's ports, applications and directories. Do not run real accounts, products, system scheme registration or auto-update. Do not clear other people's caches. Mark an unavailable profile BLOCKED with the reason and continue the independent checks.
5. The local `typescript-frontend-template` is developed separately. Take an immutable copy for the check. Do not edit the main template in parallel. The component bench remains the control case, the application from the template is the second object under check. The application scenario does not replace the complex Dialog test.

### Corrections to the initial hypothesis

In the early C there were five style blocking events per size and a failed initial focus in Electron. Later, a separate Linux bench with a different lockfile, an explicit close label, `Dialog.FocusScope loop trapped focusOnIdle={false}` and two known hashes on top of the empty RNW style allowance passed the verified keyboard sequence in Chromium and in a shown Electron/Xvfb. The axe `region` remark remained, overall exit 1. One observation with ordinary deferred focus showed the transition between 100 and 500 ms. Increasing the wait to 3 seconds was diagnostics. On macOS the outcome with the fix is not confirmed. See `fixtures/ui_compare/components/Dialog/tamagui-labelled-immediate-focus.web.tsx`. Applicability to native is open.

## 1. Order and stop criteria

| Stage | What to obtain | Decision |
| --- | --- | --- |
| P0-A. Reproducibility | A clean dependency combination without an alias to someone else's React copy or hidden packages | If it does not build, localize the version or peer |
| P0-B. Dialog and CSP | Separate the effects of focus, accessible name, portal, window and CSS | A standard adapter, a wrapper fix or one web exception |
| P0-C. Mobile | Opening, input, keyboard, modal behavior and screen readers on iOS and Android | State emulator, simulator, physical device separately |
| P0-D. Reuse | One packaged set, two independently connected consumers and different brands | Decide what is ready for UI Foundation |
| P1. Delivery and update | SPA, SSG, SSR, local desktop, copying, version N→N+1→N | A conclusion for each profile |
| P1. Cost | Reproducible numbers and the amount of own code | Comparison of functionally equal versions |

Run B and C when their benches are ready, D can be prepared in parallel. The first short summary is needed after the first reproducible blockers and after P0. Do not attribute a general build failure to a widget without a control.

## 2. Clean installation and test screen

- The baseline line is Expo 58.1.4, Router 58.1.1, React and React DOM 19.3.0, RN 0.88.2, RN Web 0.21.4, Tamagui and config 3.3.3, Electron 45.8.2. Record the versions of Node, the package manager, TS for each workspace, native toolchains, lockfile, OS and engine. Check a new version in a separate experiment.
- Start with the ordinary runtime, styled `tamagui`, a shared theme, without Tailwind, the optional optimizer and the beta native runtime. Frozen install and a build from an independent copy. Check resolution of React, RN, theme context, peers and native modules for each renderer. Within one tree, a consistent identity of React and the provider is needed. Independent applications may have different installations.
- Compare the selected Metro, server and TypeScript entry points. Document Expo Doctor warnings, TS 7 being outside the supported matrix, errors without `skipLibCheck`, RN/DOM lint gaps. Excluding a package from the check does not prove compatibility.
- Two Selects with different IDs, an ordinary Dialog with a nested Select, a disabled control, a field with an error and a long list. Include two equal labels with different ids, disappearance of the selected option, async loading with a late response, closing during a request and remounting. All implementations get the same set of data and actions. Screen props do not import vendor types.
- Highlighting does not change the selected value. Cancel keeps the selection. Confirming another option triggers exactly one action. A repeated selection, a disabled option or a stale response does not produce events. Disappearance of the selected ID does not silently substitute the first item.


## 3. P0-B. Focus, accessibility and browser restrictions

**Control.** Reproduce separately the original Select, the accessible name only, `focusOnIdle={false}` only and both changes. Compare mouse, keyboard and programmatic opening. Record where exactly the prop is set and whether the selected version supports it. Do not mix lockfiles. A green Linux/Xvfb with the remaining `region` remark and a different installation does not close macOS, Windows or your own build.

- First in the foreground on a real window. Log `document.hasFocus()`, `focusin/out`, the active element and the state of the selected item before opening, on the first frame, during the animation, after completion, after closing. Only then run axe. Keep the trace for an inactive window too. A delay in the test, a repeated click, a forced `focus()` from the test can hide a failure.
- Tab/Shift+Tab, arrows, Home/End, typeahead by prefix, Enter, Space, Escape during the animation and after it. In a nested list, the first Escape returns focus to the trigger, the second closes the Dialog and returns focus outside. Check real focus or the documented `aria-activedescendant` model, no trap after unmounting, the impossibility of activating the background, a controlled parent's refusal to close the window. Repeat 20 cycles with reduced motion and without it. Do not allow focus to be lost to body after an operation completes.
- Run the scenario in Chromium, WebKit, Firefox, in a built Electron on macOS, Windows, Linux. VoiceOver/Safari and NVDA on Windows separately. Record the announced name, role, selection, error description. For `region`, identify the landmark owner, check the portal placement and repeat the full axe without excluding the rule. Record the axe version, impact and nodes before/after. Reference points: [APG Dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) and [Combobox](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/).


**CSP.** Three nested controls: minimal Expo/RNW, plus Provider and themes, plus complex widgets. One release build per profile, real headers on every response. Check scripts and styles separately, including `style-src-elem` and `style-src-attr`. Attach `securitypolicyviolation` collection before the application starts. Collect origin, directive, element, initiator, version and SHA-256 of the content without user data.

1. Desktop serves a local `single` via `app://local`. Without a network, go through cold start, reload of a deep link, open, scroll and close two overlays, switch the theme and resize the window. Check the real geometry, computed styles, focus, scroll-lock and cleanup. Note violations without a visible effect too.
2. Separate the Expo reset, the empty RNW style nodes, Tamagui CSS, dynamic positioning and the Router bootstrap. Re-check the previous two hashes and five events on fresh bytes. First external CSS, then a reproducible list of hashes of static blocks. Remove one allowed hash in the control and show that the test is sensitive to blocking. Repeat after two builds and a theme change. For SSR, check a unique nonce for every response on the supported path. A static nonce, disabling webSecurity and `unsafe-inline` do not close the check.
3. In desktop, check sandbox, contextIsolation, absence of Node in the renderer, a ban on new windows and foreign navigation, access only to packaged resources. Run negative checks on local test files. Name the trusted processes separately. An ordinary application window does not prove independence from its JS. Guide: [Electron security](https://www.electronjs.org/docs/latest/tutorial/security).
4. If blocking remains, capture a minimal repro and the first layer where it appeared. Compare the same screen with Base UI and Ark UI under exactly the same policy only if the problem is at the widget level. If the limitation is in Expo/RNW, changing the Select will check nothing.


## 4. P0-C. Native and visual consistency

- Build iOS and Android separately with a lockfile and the standard runtime, state the Expo SDK, Hermes, architecture, SDK/OS versions, simulator/emulator or device model. Separate JS export, build, launch and operation on a device. Repeat the main scenario in release on a real iPhone and Android. If there is no bench, hand over the commands and the specific missing resource. Do not pass off Expo Go or a web viewport as a device.
- Check [Select with Adapt and Sheet](https://tamagui.dev/ui/select), Dialog and the nested overlay on the native branch. Explain disabling a variant by a concrete defect. Check passing the theme, locale and one test React Context through a portal, scroll, virtual keyboard, safe area, focus return, Android Back, swipe, touch outside the window, changing orientation and size during input, return from background, remounting, VoiceOver and TalkBack. On cancel and double tap, the action must keep the semantics of section 2.
- Compare the whole screen at 320×568, 390×400, 667×320, 1024×320 and an ordinary desktop, at 200% font/zoom, RTL, a long German and Russian string. A long address and amount are fictitious. Input of `1,5`, `1.5`, an empty, an overly precise and an overly large value, paste, IME, a local error without losing the input. Significant digits must not be hidden with an ellipsis. The action, cancel and error must remain reachable.
- Brands × light/dark, System change without restart, High Contrast, Reduced Motion and both densities. Record separately the implemented and still missing modes. From DTCG to Style Dictionary and the Tamagui theme, check the common list of roles, refusal on a missing token, the actual `onAccent/accent` pairs, disabled, hover, focus, reduced motion. Compare roles and results, allow platform differences in the system keyboard and fonts. Screenshots with the same data before and after a theme change.


## 5. P0-D. Two consumers and the price of a shared library

Switching the theme in one workspace does not yet confirm independent consumption. If UI Foundation does not yet have a suitable release, make a one-off local library under your own test name. Keep the `pack`, file list, exports and hashes. State that it is a prototype.

1. Two clean directories outside the workspace. Install the same tarball without links to the sources. A is Expo/RNW and native, a conditional QSP asset selection and a long address. B is an independent web host on React DOM, a dense panel, workspace selection, a table, search, request cancellation and a late response on workspace change. Different brand tokens. Without real SDKs, accounts and keys.
2. Check identical selection and error rules, absence of a second copy of React/context, resolution of types and `.native`/`.web` at build and at runtime. Load the independent logic without React. Check by the graph and the build that there is no RN, DOM, Electron, Node, GM Host, payment or product code in the independent module. Measure the price of RNW for a DOM host. If Teams has to change its router or all of its CSS for one field, extract a shared contract and tests and keep a separate web adapter.
3. Change the theme, locale and size of an instance independently. Mount two roots, remove them in different order. Check state isolation. Compare the convenience of a single API on two different scenarios.
4. Change one behavior and one shade. Update both from N to N+1 and return to N without manual source synchronization. Check refusal on an incompatible peer, a removed token and a forbidden import. Attach the package size, the consumers' diff and the number of local workarounds.


## 6. P1. Three web modes and shells

Use different output directories, a clean production build and a real HTTP client for each experiment. State the route-level mode. The `render.cjs` file by itself does not confirm that a request was rendered. Check the [static mode](https://docs.expo.dev/router/web/static-rendering/) and the [server mode](https://docs.expo.dev/router/web/server-rendering/) against the specific Router version.

| Mode | Mandatory check |
| --- | --- |
| SPA / single | Direct link, refresh, back/forward. Fallback only for navigation, 404 for a missing asset. Content before JS is explicitly marked as a shell. |
| Static / SSG | Generate two parameterized public routes with different values. Check the initial HTML, direct entry to both without JS, an unknown URL, loading under a subdirectory and then hydration. No hidden SPA fallback. |
| Server / SSR | Start the adapter. Send concurrent requests for one path with different safe test data. Check different HTML before JS, a match after hydration, absence of a shared mutable store, of cache carry-over between requests and of leaks on error or cancellation. |
| Desktop | The built artifact starts without a server and network, keeps a local origin, does not pull SSR modules or Node into the renderer. A separate status for each target OS. |
| Native | Isolated initialization, restoration after background, native bridge version and unavailability of browser-only APIs are checked in the application. |

Check the text and accessible name of a Select with a non-empty initial QSP via the documented `renderValue` and with deferred option loading. Save the HTML before JS, the first render, the sequence after hydration and the actions after it. Control changes of language, theme, font size and time zone. A test with JS disabled must not itself wait for the hydration event. Disable production-specific SDKs. Test markers of private data must be absent from HTML, source maps, JSON, caches and logs. Do not pass payment authority, passwords or private data to the rendering server at all.


## 7. Template and maintenance check

If a local copy of `typescript-frontend-template` is provided, first read its README, AGENTS, BOOTSTRAP and plan. Separate the results of the Document example from the wallet. Create two independent projects via `pnpm template:copy -- /absolute/new-directory new-id @scope/` with different names. Repeat frozen online and offline after warm-up, `pnpm check:changed` on a test change, `pnpm check:fast`, `pnpm check`, the separate `pnpm test:live` and `pnpm test:plugin-author` on the specified Linux x64. Do not change the platform check to bypass a refusal.

- Go through creating a new feature by the guide. Make sure the documentation, exact dependencies, FMS, CMS, import boundaries, public exports, typed lint, install consumers and refusal on a forbidden import work in the copy too. Check that there are no traces of the former scope in TSX, imports, internal keys, slug and scheme, and that external dependencies are preserved. An update in the template must not silently change the created projects.
- Check that GM, the live LMU example and the Extension Foundation author kit do not end up in the mobile and browser runtime. Count Node/ESM evidence only for Node/ESM. A separate live profile of the target platform needs a state and resource owner, operation of an old operation during switching, refusal of an incompatible update, departure of the old version, restoration. Until then, an ordinary build with a restart.
- Measure the Expo baseline and the same screen with the theme and complex widgets. Record separately cold start to interaction, list opening, dropped frames, JS and CSS size by route, memory before and after 20 cycles. Release without a debugger, the same bench and data, several repeats, median and range. To compare the optimizer or beta runtime, change one factor. Record build time, adapter code and test code separately. Do not assign an arbitrary threshold without the owner.


## 8. How to return the result

Make one index and small reproducible fixtures. For every matrix row use **PASS / FAIL / BLOCKED / NOT RUN**. PASS requires an executed scenario and verifiable assertions. For every failure you need the expected and actual behavior, a baseline control, a minimal reproduction, the importance for the user, a fix option, the price and a re-check. Keep the SHA of the sources and lockfile, versions, commands, anonymized logs, screenshots, traces, checksums of local artifacts and the status of the original bug after the fix. Do not add node_modules, secrets and platform builds to Git.

| Decision | When to recommend |
| --- | --- |
| Tamagui for a verified component | The corresponding P0 passed on every claimed target. Permit component by component. |
| Local adapter | A specific widget does not pass P0, another primitive on the same screen passes. Keep the same events, theme and tests. |
| Repeated choice of shell or UI | A common blocker of CSP, native, focus or delivery and no supported fix. Compare the cost of the solution on the same matrix. |
| Package extraction | Both independent consumers passed D, the owner and version are defined. If only the theme data and scenarios matched, limit the first delivery to them. |

Re-check the RN Primitives/Reusables variant only taking into account the previous ARIA problem and the nested mode regression after the workaround. Do the Ark and Base comparison symmetrically. A failure of one SSR mode does not rule out a separate static site. Any actual blocking of the main flow by a screen reader or keyboard keeps the component's negative status.

At the start of the report give the owner four short conclusions: what can be taken now, where a local implementation is required, what blocks the release, what to take into the next product. In a separate paragraph list the work remaining for Rust/Devnet and real devices. None of these UI runs serves as clearance to work with money.


## 9. Addendum on the real template of 21 December. Include in P0-A

The local source is `agent-teams-ai/typescript-frontend-template`. Start with `IMPLEMENTATION_PLAN.md` and `BOOTSTRAP.md`. The snapshot, results and a separate proposal for Central are in `<handoff>/typescript-frontend-template-review-2026-12-21`. In the template, the main checks of the example and renaming passed. The example contains no payment UI. When repeating with unchanged inputs, start with the remaining gaps.

1. Run `pnpm --dir apps/universal exec tsc --noEmit --skipLibCheck false --pretty false` independently of the standard typecheck. **122 diagnostics in dependencies** were found on TS 7.1.2. The application's local check keeps `skipLibCheck: true` from Expo. Reproduce on clean Expo, then add Router, RN, DOM and Tamagui one at a time. Separate global type conflicts, undeclared types, unavailable subpaths and declaration errors. Check a supported TS version, separate web/native configurations and compatible package versions on separate lockfiles. An honest result with declaration checking is needed. Do not add `any` stubs or source exclusions.
2. The central admission, pinned at `3be67a0523e4217999a052e8842393785f8e3300`, requires declaration checking and reads up to 256 KiB per file. The lockfile here is 861 386 bytes. A local draft fix changes only the budget of the root pnpm lock to 1 MiB. Its tests passed, the result with it is still `incomplete` on TypeScript. Keep the real lock. Any change to the common rules is decided by their owner.
3. In the final matrix, separate `pnpm check`, central admission, the separate EF author kit on Linux x64, application launch and accessibility. Do not publish the template, research materials or the patch. Hand over minimal repros and the exact criterion for lifting each blocker.
