# Choosing the styling stack: web + Expo/RN + Electron, token-first (research of 2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. Items labelled as unconfirmed are not verified.

Labels: [F] verified fact (source), [O] author's opinion/conclusion, [?] not confirmed. Data was collected via gh API / npm registry / official docs on 2026-12-19. Caveat: some docs pages were read through WebFetch (a small model paraphrases), such places are marked "(paraphrase)" - verify them manually before deciding.

## 0. Summary

- No candidate offers "one API + mature + many years without risk". Main conclusion: the safest path for a multi-year project is tokens as the single owner (TS/DTCG -> generation), with replaceable rendering layers (hybrid, item 5). [O]
- RSD+StyleX: ideologically the most "correct" (web standards), but as of today it looks like a project with fading momentum: no npm release since 2026-01-09, the creator is outside Meta, native CSS coverage is incomplete. [F+O]
- Unistyles 3 + RNW: the liveliest and most convenient on native, but bus factor = 1, breaking changes in minors, web = runtime (not static), no replacement for the Babel plugin for Vite/Next after 4.0. [F+O]

## 1. React Strict DOM (RSD)

### 1.1 Facts about the project
- npm react-strict-dom 0.0.55, published 2026-01-09; latest releases: 0.0.54 (2025-10-02), 0.0.55 (2026-01-09); there are no new versions on npm since then (`npm view react-strict-dom time`). GitHub Releases: the latest tag is 0.0.54. [F]
- The repo moved facebook -> react/react-strict-dom (https://github.com/react/react-strict-dom), 3580 stars, 104 open issues. [F]
- Peer: react ^19, react-dom ^19, react-native >=0.79.5; depends on @stylexjs/babel-plugin ^0.18.3 (on main; current StyleX is 0.19.2). [F] https://github.com/react/react-strict-dom/blob/main/packages/react-strict-dom/package.json
- Commits in the last 90 days (since 2026-09-19): 4 commits, 3 authors (SamChou19815 - 2 Flow types, ZainnQureshii - fix matrix translation, rubennorte - public RN exports). Since 2026-01-01: ~21 commits; by month since October 2025: 13/5/15/1/1/0/2/10/4/0/0/1/4 (Oct25...Nov26). [F, gh api commits]
- Who: SamChou19815 (Facebook/Meta, Flow), rubennorte (Meta, RN core), martinbooth (Meta, company=Facebook), yaminyassin (Constellation Tech Hub, external), NickGerleman (RN core). The creator Nicolas Gallagher: last commit 2026-01-09 (release 0.0.55); GitHub profile bio "Creator of Normalize.css, React Native for Web, and React Strict DOM. Ex-Meta, Ex-Twitter", company "Pierre Computer Company". [F, gh api users/necolas]
- Conclusion [O]: the core author has left, active reviews/features have almost stopped since summer 2026; maintenance commits remain. This is the most serious risk for a "multi-year" bet.

### 1.2 Whether Meta uses it on native
- necolas, 2025-02-11 (Discussion #270): "React Strict DOM is already used in production at Meta to render web components using React Native on VR for Facebook and Instagram. Hundreds of web components were converted..." [F] (via the GraphQL API for discussions). From the same reply: "it is not a total replacement for existing React Native JS APIs". No confirmation regarding the Threads/Instagram/Facebook mobile applications; Threads mobile is native. [?]
- README: "Building with RSD is helping teams at Meta ship features faster, to more platforms, with fewer engineers." [F]
- No recent (2026) public statements/React Conf or App.js talks about growing use of RSD were found. [?] A talk by Gallagher on GitNation (React Advanced/Node congress) exists: https://gitnation.com/contents/react-strict-dom-cross-platform-react-based-on-the-web [F]
- Assessment [O]: confirmed prod = VR surfaces (Quest) with web components; not a mass-market mobile application. For comparison, StyleX (without RSD) really is used at scale at Meta (Facebook, Instagram, WhatsApp, Messenger, Threads - https://engineering.fb.com/2025/11/11/web/stylex-a-styling-library-for-css-at-scale/) and at Figma, Snowflake, Linear (migration completed, https://linear.app/now/styling-linear-for-the-future-stylex).

### 1.3 What is not supported on native (docs, paraphrase)
Source: https://react.github.io/react-strict-dom/api/css/ and /api/html/ (+ https://github.com/react/react-strict-dom/blob/main/packages/website/docs/contribute/02-technicals/02-native.md)
- Layout: no CSS flow/inline/inline-block/inline-flex/grid (issues #1, #2; the docs say: "can result in unexpected layout of text relative to web"). block is emulated by a flexbox approximation. position: fixed/sticky - none. [F]
- Animations: css.keyframes/animation* - none (issue #3 open since 2024-02); transitions - a polyfill through Animated; issue #482 "Publish react-strict-animated" is open. [F]
- Values: calc(), clamp(), min(), max() - none (issue #418 open); url() none. [F]
- Transforms: rotate/scale/translate (individual properties), matrix3d, translate3d and others - none. [F, paraphrase]
- Pseudo/media: :hover/:active/:focus, ::placeholder, @media (width, prefers-color-scheme), reduced-motion - by polyfill (React context + JS). Known bugs: media query in defineVars on a device (#283), dark default is ignored (#456), kebab-case in defineVars (#505). [F]
- Text: issues #278 "Better style support for text on native", #474 (text selection on iOS), #136 (lineClamp on Android kills select). Text style inheritance is emulated through Context. [F]
- HTML: no dialog, form, select, option, svg, progress, input checkbox/radio/date/file/color; no href/target on `a`; onClick is not native (mapped onto pointer events, paraphrase - verify); many aria-* are not supported (#422, #524). [F, paraphrase]
- Buttons/Pressable: bugs #374, #491 (Button unclickable after changing disabled/colour). [F]
- Mixing RSD and RN styles: "Mixing RSD and RN elements in the same file is not recommended. Don't mix RSD styles with RN styles either" (necolas), for interop `compat.native`. [F]
- Types: the package is written in Flow, TS d.ts are generated; web and native d.ts diverge (`compat` is absent from the web types) - a problem for a TS monorepo (comment by joaqo in #270, 2026-01-28); monorepo bug #260. [F]
- Native carries a runtime overhead: "some overhead is inherent when you're adding features missing in React Native core" (necolas). There are no quantitative public benchmarks; the repo has packages/benchmarks (perf, size), the figures are not published in the docs. [F/?]

### 1.4 Direction of RN core
- RN 0.77 added display: contents, boxSizing, mixBlendMode, outline (New Arch only) https://reactnative.dev/blog/2025/01/21/version-0.77 ; boxShadow/filter earlier. RSD docs: "RSD has helped drive the addition of new capabilities to React Native so that they match W3C specifications" [F]. RN 0.82 - New Architecture only; 0.85 (2026-04) removes Legacy Arch, Shared Animation Backend (Animated flexbox on the native driver); 0.86 (2026-06-11) with no user-facing breaking changes; the RN, React, Metro, Yoga repos moved facebook -> react org (React Foundation). Currently RN 0.89.1, Expo latest 58.1.4 (SDK 57 = RN 0.86). [F]
- [O] RN's movement toward web specs is real, but the pace of "CSS compatibility" in core does not guarantee that RSD survives: RSD is needed precisely as a polyfill layer; if core closes the gap, RSD gets thinner, and conversely - if Meta loses interest, the polyfills are left without an owner.

### 1.5 Expo + RSD + RNW
- RSD is not mentioned in the Expo docs/releases for SDK 56/57 (changelog sdk-57; a search of expo/expo yields only docs talks.ts). There is no official support/template from Expo. [F]
- On the other hand, RSD has a working example apps/expo-app: expo ^56.0.0, react 19.2.3, RN 0.85.3, rsd 0.0.55; setup = babel preset `react-strict-dom/babel-preset` on top of `babel-preset-expo` + a PostCSS plugin for web extraction; metro.config unchanged. Docs: "requires latest Expo SDK with New Architecture". [F] https://github.com/react/react-strict-dom/tree/main/apps/expo-app
- RSD on web does not use react-native-web: it renders real DOM (div/span) and StyleX CSS; RNW is not needed for it. This is a plus for headless widgets (see 1.7). [F: README/docs; conclusion]
- Issue #359: data-layoutconformance="strict" conflicts with the expo-router Stack. [F]

### 1.6 Tokens in RSD
- css.defineVars / css.defineConsts / css.createTheme; files must be named `*.css.{js,ts,tsx...}`, "Only CSS variables can be defined in these files", each call is a named export. [F] docs learn/05-theming-components.md
- On web: CSS custom properties; on native: a polyfill through React Context ("CSS Custom Properties, Media Queries, Inheritance, Relative Units - by using React Context"). Dark mode: @media (prefers-color-scheme) inside the value. [F]
- Limitation for token-first [O]: tokens must be statically computable literals; importing values from an arbitrary TS module is restricted. In practice - generate .css.ts from DTCG/Style Dictionary (style-dictionary 5.8.1 on npm; I did not check for a ready stable stylex transform in the ecosystem [?]).
- Support for "theme change on user command" (not only the OS) - through createTheme and passing theme into an element's style. [F]

### 1.7 Headless web widgets (Zag/Ark, Base UI)
- Since RSD/StyleX outputs DOM + className on web, styling Base UI/Zag through `stylex.props()` -> className/style is standard [O, architecturally; not verified in this spike]. These libraries do not work on native (DOM), so interactive widgets (select, dialog, menu) are needed separately (.native.tsx) in any option. This is a structural limitation of all candidates.

### 1.8 Electron
- Renderer = Chromium + web build; StyleX/RSD web through Vite/webpack/PostCSS - like ordinary web. No separate problems found. [O] (@stylexjs/unplugin 0.19.2 - Vite/Rollup/webpack/esbuild).

## 2. StyleX

- 0.19.2 (npm 2026-11-12), releases: 0.16.0 2025-09-26 ... 0.17.5 2026-01-21, 0.19.1 2026-09-15, 0.19.2 2026-11-12. Still 0.x (no 1.0 roadmap found [?]). Repo meta/stylex (facebook/stylex), 10.6k stars, 303 open issues; community: contributors nmn, mellyeliu, necolas, henryqdineen. In the last 90 days: ~40 different authors, active core ones: mellyeliu (22), henryqdineen (17), vjeux, dwei-figma (Figma). [F]
- Scale: the standard styling system at Meta (FB, IG, WhatsApp, Messenger, Threads), externally Figma, Snowflake; Linear has migrated (2026-08). The Meta Astryx design system (beta 2026-06-18) is built on StyleX, web only. [F]
- Build-time: compiler -> static atomic CSS; defineVars -> CSS variables, defineConsts are inlined. On size: "Atomic classes reduced CSS size by 80%" (Meta eng blog). I found no other independent benchmarks with links. [F/?]
- Integrations: @stylexjs/unplugin (Vite, Rollup, esbuild, webpack), postcss-plugin, Next; a community SWC compiler in Rust (@stylexswc/*, 0.20.2). [F]
- StyleX has no native runtime of its own: native goes only through RSD. [F]

## 3. Unistyles 3 + react-native-web

### 3.1 Project and people
- react-native-unistyles 3.9.1 (npm 2026-12-08), 2986 stars, GitHub issues 0 open (the tracker has been cleared), pushed yesterday. Peer: react-native >=0.85, react-native-nitro-modules, reanimated, edge-to-edge, @react-native/normalize-colors; docs: Expo SDK 56+, RN 0.85+, React 19, Xcode 16.4+, New Architecture is mandatory with no opt-out, Expo Go is not supported (a dev build is needed). [F] https://www.unistyl.es/v3/start/getting-started (paraphrase), npm
- Maintainers: jpudysz (Jacek Pudysz) ~2320 contributions, Brentlok 304, then dozens of others. In the last 90 days: 322 commits by jpudysz out of ~380 (~85%), the rest one-offs. jpudysz's profile: company "Margelo", "SWE at Margelo". Sponsors: 3 (GitHub Sponsors). [F] -> bus factor practically 1.
- Risk signal [O]: the Unistyles repo now contains a port "Unistyles for NitroUI (alpha)" - NitroUI = Margelo's React framework "that is not React Native". The author's/employer's focus is probably shifting partly; for the RN version this is not yet reflected in releases (3.9.x ship every 1-2 weeks).
- Releases (12 months): 3.0.16 (2025-10) ... 3.2.5 (2026-05) ... 3.3.0 (07-10), then 3.4.0 (10-01), 3.5.0 (10-05), 3.6.0 (10-21), 3.7.0 (10-28), 3.8.0 (11-02), 3.9.0 (11-25), 3.9.1 (12-08): 8 minor releases in 10 weeks. [F]
- Breaking changes in minors [F, release notes]: 3.4.0 - min RN 0.81; 3.7.0 - UnistylesRuntime.themeName is always the app theme; 3.8.0 - min RN 0.85 / Expo 56; 3.9.0 - the Babel plugin is deprecated and will be removed in 4.0, styles.useVariants() no longer mutates styles (there is a codemod). 4.0 is explicitly planned.
- Native part: C++ + Nitro Modules (react-native-nitro-modules latest 0.37.2 - pinning is recommended), modifies ShadowTree directly (uses ShadowNode::getFamilyShared()); in releases: race fixes (nativePropsMutex), memory leaks on reload, screen freezes, React Compiler memo, Suspense. These are normal "childhood" diseases of deep integration, but also the main class of risk during RN upgrades. [F]
- Performance: "adds under 0.1 ms to your StyleSheet" (README, their own claim); 3.6.0 table: plain view re-render 13.0 -> 6.4 (3.5.3 -> 3.6.0, units not given); web: rule updates in 3.8.0 are 2-8x faster, a repeat with no changes 100x. I found no independent benchmarks. [F claim / ?]

### 3.2 Web story
- Unistyles web: "first-class support for React Native Web"; also custom web (getWebProps from react-native-unistyles/web). Generates CSS at runtime (rule by rule into a stylesheet), classes + pseudo-classes; not static extraction. Themes: the CSSVars setting (default true) turns string theme values into CSS variables - switching the theme = changing the class on html; numbers/functions do not get CSS vars. [F: setup-guide, release notes 3.8.0]
- Bundlers: Metro - `withUnistylesConfig` (recommended since 3.9.0); Rspack/Rsbuild/Re.Pack - experimental `UnistylesPlugin`; Vite/Next/webpack - only the deprecated Babel plugin, "no replacement yet", removed in 4.0. [F] -> For Electron+Vite this is an explicit migration risk.
- Known web problems: SSR hydration, Safari < 16.4, withUnistyles adds a wrapper View and breaks SVG, Reanimated animated styles on web (fixed in 3.6.0). [F]
- RNW itself: 0.22.0 (2026-12-14) - the first release under the React Foundation, repo react/react-native-web, rewritten in TypeScript, ESM-only, React 19 required, browsers Chrome/Edge 96+, Safari 15.1+. Main committer in the last 90 days: zoontek (173 of ~190 commits). Before that RNW was "in maintenance mode" (ITNext). [F] https://github.com/react/react-native-web/releases/tag/0.22.0 ; [O] RNW is alive, but also depends on almost one person.
- Electron: renderer = web, behaves like ordinary RNW web. No native modules needed. [O, not verified by running]
- Tokens/typing: themes as TS objects, `UnistylesThemes` through declaration merging -> full typing of theme in StyleSheet.create(theme => ...); breakpoints, variants, adaptive themes (names light/dark). [F, README/setup-guide] TS tokens are used directly, without generation - this is the main advantage for token-first.

## 4. Uniwind (briefly)
- uniwind 1.14.1 (2026-12-14), MIT, npm maintainers - the same jpudysz and brentlok (repo uni-stack/uniwind); Tailwind >=4, RN >=0.81 (peer), Metro integration; the free version works in Expo Go; Pro is paid (seat-based), on the Unistyles C++ engine, without Expo Go. [F] docs.uniwind.dev/pro-version (paraphrase)
- [O] Tokens live in CSS (@theme), not in TS -> worse for token-first on TS; plus a shared dependency on the same people (bus factor). I do not recommend it as a foundation.
- NativeWind 4.2.7 exists but was not researched.

## 5. Hybrid: StyleX on web + separate native styling, tokens from a shared source
- Scheme [proposal]: tokens.json (DTCG) or `tokens.ts` -> a generator (own script or Style Dictionary 5.8.1) produces: (a) `tokens.stylex.ts` (defineVars/defineConsts) for web/Electron, (b) `theme.ts` (plain TS object) for native, plugged into Unistyles or into a 30-line `useTheme` of our own + RN StyleSheet. Shared components - through a layer of primitives (Box/Text/Stack/Pressable) with `.web.tsx` / `.native.tsx`.
- Pros: each side uses the most mature option: StyleX for web (10.6k stars, Meta + Figma + Linear), native - bare RN (without third-party C++), or Unistyles optionally. Easy replacement of either side (contract = tokens). Headless web (Base UI/Zag) works naturally; on native, our own primitives.
- Cons: two render layers for primitives (~15-30 components: Box, Text, Stack, Button, Input, Icon...), parity has to be maintained with discipline; no "one style for both platforms" for pages; the generator is our code.
- StyleX limitation: tokens in `.stylex.ts` cannot import arbitrary values -> generation is mandatory (this is a plus for a "single owner").

## 6. Ranking (multi-year project, adjusted for risk) [O]

| # | Option | Why |
|---|---|---|
| 1 | Hybrid: token generation + StyleX on web/Electron + RN StyleSheet/(Unistyles opt.) on native | Minimal lock-in, no bet on a single project with bus factor 1 / fading momentum; the price is two layers of primitives. |
| 2 | Unistyles 3 + RNW (+ headless web through `getWebProps`/className) | Best DX and the most active development; but 1 maintainer (Margelo), a breaking minor every 1-2 months, runtime CSS on web, Vite without a replacement for the Babel plugin, no Expo Go. Acceptable if you accept the upgrade rhythm and pin versions. |
| 3 | RSD + StyleX | The best idea (web standards, no RNW), but as of 2026-12: no release for 11 months, ~4 commits/90 days, the creator has left, native gaps (grid, keyframes, calc, inline layout), Flow-first types, "do not mix with RN". Too early now; revisit on the triggers below. |
| - | Uniwind | Tailwind model, not TS tokens; the same people. |

What would make the choice a mistake:
- Hybrid: if the team cannot sustain two layers of primitives/parity; if a requirement appears for "the same page code on all platforms without .web/.native".
- Unistyles: the author leaves/burns out (Margelo -> NitroUI); RN 0.9x breaks the ShadowTree hooks; 4.0 removes the Babel plugin without a replacement for Vite (Electron build); Expo Go support is needed.
- RSD+StyleX: no releases/maintainers and we have to fork; grid/keyframes/calc/inline text are needed on native; the TS monorepo runs into Flow types and the web/native d.ts divergence; static token requirements.

Triggers for revisiting RSD: a release >=0.1 or 1.0 on npm; >=10 commits/90 days from >=3 people; public confirmation from Meta about mobile applications; closing of #3 (keyframes), #418 (calc), layout.

## 7. Spike plan (for a subagent, scratch-dir, ~1-2 days)

Common: Node LTS, pnpm, scratch `~/scratch/styling-spike`; one TS library `tokens` (color light/dark, space, radius, type scale, 1 non-string number), reference set: Screen with Card, Button (hover/pressed/disabled), TextInput, Text with lineClamp, list of 1000 items, theme switching (system + manual), breakpoint compact/regular, one opacity/translate animation.
1. tokens: `tokens.ts` -> script generating `tokens.stylex.ts` and `theme.ts`. Criterion: changing one token updates both platforms without manual edits.
2. Option A (Unistyles): Expo SDK 58 dev build (iOS sim + Android emu) + Vite web + Electron (electron-vite) with RNW 0.22. Criteria: Vite works with the Babel plugin (in 3.9); Metro integration on native; theme switch on native/web/Electron <100 ms without freezes; typed theme; types pass `pnpm exec tsc --noEmit` (TypeScript is installed in the spike project).
3. Option B (RSD+StyleX): an Expo app modelled on apps/expo-app from the RSD repo + Vite web (+ Electron). The same screens. Criteria: what from the set does not render identically (lineClamp, hover, breakpoint, animation, inline text with a link, gap/position); write down the list of workarounds; TS types without patches; defineVars with dark/theme switching on native.
4. Option C (hybrid): web = Vite+StyleX unplugin (+Electron), native = RN StyleSheet + theme.ts, .web/.native primitives. Criteria: how many lines per primitives layer; visual parity (screenshots).
5. Headless: on web, Base UI (Select, Dialog) and Zag/Ark (Menu) with styles from tokens (A through className/getWebProps, B/C through stylex.props). Criterion: the data-*/aria state is styled without hacks; on native - stubs.
6. Measure (identically for A/B/C): cold start and TTI on a mid-range Android (release), theme change time, FPS of a 1000-row list, JS bundle and CSS size (web), build/HMR time. Record the numbers in a table.
7. Upgrade probe: raise RN/Expo by one version (58 -> next canary/59) and see what breaks for A and B; record the time to fix.
8. Report: criteria matrix (parity, DX, types, number of workarounds, upgrade fragility), recommendation; do not commit into the project, scratch only.

## Sources
- https://github.com/react/react-strict-dom (commits, issues, discussions/270 via gh API)
- https://react.github.io/react-strict-dom/api/css/ , /api/html/
- https://github.com/react/react-strict-dom/tree/main/apps/expo-app
- https://github.com/facebook/stylex , https://engineering.fb.com/2025/11/11/web/stylex-a-styling-library-for-css-at-scale/ , https://infoq.com/news/2026/09/meta-astryx-design-system
- https://github.com/jpudysz/react-native-unistyles (releases 3.4-3.9), https://www.unistyl.es/v3/start/getting-started
- https://github.com/react/react-native-web/releases/tag/0.22.0
- https://reactnative.dev/blog/2026/06/11/react-native-0.86 , https://reactnative.dev/blog/2025/01/21/version-0.77 , https://expo.dev/changelog/sdk-57
- https://docs.uniwind.dev/pro-version
- npm registry (react-strict-dom, @stylexjs/stylex, react-native-unistyles, react-native-web, uniwind, expo)
