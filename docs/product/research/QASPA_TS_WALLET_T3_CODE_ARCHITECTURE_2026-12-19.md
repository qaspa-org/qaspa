# T3 Code / create-t3-turbo: how they actually share code between web, mobile and desktop (2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. See the source's own notes on what was not checked.

Cloned (depth 1) into scratchpad/research/t3/: `t3code` (pingdotgg/t3code, 105k stars, GitHub description: "The best way to control Claude Code, Codex and more from any computer or phone") and `create-t3-turbo` (t3-oss/create-t3-turbo, ~6.1k stars, "Clean and simple starter repo using the T3 Stack along with Expo React Native"). t3.chat: there is no public repository (gh search for t3dotgg is empty), the site returns 429, it cannot be studied.

Paths below are relative to t3code/ (unless stated otherwise); the counts were obtained with find/grep over the clone.

## 1. What T3 Code is
Not a "chat" but a GUI for coding agents (Codex, Claude Code, Cursor, OpenCode...). A Node WebSocket server wraps the agent CLIs, and three clients (web, desktop, mobile) connect to it (AGENTS.md: "T3 Code has 3 key app surfaces: web, desktop, and mobile"). This matters: the clients are thin relative to the server, the business logic is on the server.

## 2. Monorepo layout (pnpm workspace + vite-plus `vp`)
pnpm-workspace.yaml: apps/*, apps/mobile-nitro/Modules/*, packages/*, evals, infra/*, scripts.
- apps/web: React + Vite, ~2234 ts/tsx files.
- apps/desktop: Electron 44 (electron-builder, electron-updater), 316 files.
- apps/mobile: Expo 58 / React Native 0.88, ~1523 files.
- apps/mobile-nitro: a SECOND mobile client (Nitro UI, nitro-ui-* packages). So they have two parallel mobile implementations.
- apps/server, apps/marketing (Astro), apps/docs.
- packages/ ~35: contracts (wire types, Effect schema), shared (utilities, subpath exports, no barrel), client-runtime (shared client core), provider-*, source-control-*, secret-provider-* and so on.

## 3. What is actually shared
LOGIC is shared, not UI.
- packages/contracts: wire contracts for server/web/mobile/desktop (AGENTS.md: "Wire changes go in packages/contracts").
- packages/shared: pure utilities. Imports in the UI: composerContextReferences (64), model (53), path (52), assistantCitations (43), keybindings (39)...
- packages/client-runtime (README: "Shared client behavior for web and mobile"): subpaths authorization, connection, environment, rpc, relay, state/<domain>, voice-input, platform. Importers: web 834 files, mobile 554 files. Inside are ~150+ files of pure client logic (pullRequest*.ts, threadRow*.ts, issueList*.ts, modelSearch.ts, composerThreadItems.ts, readAloud.ts, workflows.ts...) with tests.
- State: Effect Atoms (`@effect/atom-react`) in web and mobile on top of shared `state/*` constructors.
- Platform abstraction: `packages/client-runtime/src/platform/{capabilities,persistence,source}.ts` - Effect `Context.Service` interfaces; "Platform applications provide platform services". Implementations: apps/mobile/src/persistence/{mobile-storage,mobile-secure-storage (expo-secure-store),mobile-database (expo-sqlite)}.ts; desktop: apps/desktop/src/settings/DesktopSavedEnvironments.ts, safeStorage; web: apps/web/src/environments/primary/*, clientPersistenceStorage.ts. This is clean DI inversion, not `.native.ts`/`.web.ts`.
- i18n: translations are duplicated per app (apps/{web,mobile}/src/i18n/translations), shared package gt-i18n.

NOT shared: UI components, styles, routing, design tokens (as code).

## 4. Styles
- Web: Tailwind v4 + shadcn-like primitives on @base-ui/react in apps/web/src/components/ui (~60 files: button, dialog, menu, sidebar...). docs/internals/10_web-ui.md: "Style with Tailwind classes", lint `shadcn/no-restyle`.
- Mobile: Tailwind v4 + **Uniwind** (uniwind 1.13.2; apps/mobile/global.css: `@import "tailwindcss"; @import "uniwind";`), generated themes (generated-uniwind-themes.css). Not NativeWind. Own UI kit in apps/mobile/src/components/ui (~150 files, many `.android.tsx` / `.ios.tsx` / `.types.ts` variants: Button, Sheet, Menu, Dialog, SegmentedControl...), built on native UIKit/Material controls, `@expo/ui`, custom forks of react-native-screens.
- Tokens: there is no shared token package. Tokens are duplicated in CSS (apps/web/src/index.css versus apps/mobile/global.css) and synchronised manually/by scripts (for example `icons:export`, generated-uniwind-*).

## 5. Routing
- Web: TanStack Router file-based (apps/web/src/routes/_chat.settings.*.tsx and so on); in Electron hash history is enabled (appInit.tsx: `getRouter(isElectron ? createHashHistory() : createBrowserHistory())`).
- Mobile: React Navigation 7 native-stack (apps/mobile/src/Stack.tsx, custom createV5StackNavigator), NOT Expo Router; docs/internals/12_mobile-navigation.md.
- Routing is not shared at all.

## 6. Desktop
Electron, not Tauri. apps/desktop/src: main.ts, preload.ts, ipc/, window/, updates/ (electron-updater), ssh/, speech/. The window calls `window.loadURL(applicationUrl)` (apps/desktop/src/window/DesktopWindow.ts:1069) - that is, it loads the web bundle served by the embedded server; desktop = a shell around apps/web + native integrations (webauthn, safeStorage, Clerk-electron). Build: scripts/build-desktop-artifact.ts, electron-builder (dmg/AppImage/nsis). Desktop has practically no UI code.

## 7. Use of react-native-web / Solito / Expo Router / NativeWind / Tamagui
Search across the whole repo: react-native-web, solito, expo-router, nativewind, tamagui are not used (the only matches are `react-native-webview`). There is no single UI code base on RN-Web. Web and mobile are two independent UI layers.

## 8. Duplication (specifics)
- .tsx files with the same name (excluding tests, platform suffixes normalised) between web and mobile: 45 out of 786 (web) / 481 (mobile). Examples: ProjectFavicon.tsx, RelativeTime.tsx, T3Wordmark.tsx, PierreEntryIcon.tsx, ComposerAttachmentStrip.tsx, ComposerSurface.tsx, PullRequestListRow.tsx, PullRequestReactions.tsx, ReadAloudBar.tsx, HandoffRequestCard.tsx, LinkRequestCard.tsx, SecretRequestCard.tsx, FeedbackRequestCard.tsx, MediaVideoPlayer.tsx, RenderErrorBoundary.tsx, ConnectionStatusDot.tsx, SavedViewsMenu.tsx, UsageLimitsPooled.tsx.
  Pairs: apps/web/src/components/RelativeTime.tsx and apps/mobile/src/components/RelativeTime.tsx (the `relativeTime` logic is separate in each `lib/time`; markup is their own); ProjectFavicon.tsx in three places (web, mobile, mobile-nitro/src/ui); ProviderIcon.tsx in mobile and mobile-nitro.
- It is precisely the "component + hook" layer that is duplicated, while pure computations are moved into client-runtime (pullRequestList.ts, threadRowLayout.ts, relativeTime-like things and so on). That is, they deliberately move everything they can into logic and accept UI duplicates.
- UI primitives are duplicated: web components/ui (~60) versus mobile components/ui (~150) - different implementations of Button/Dialog/Menu/Sheet/Switch/Toast/Select.
- Mobile duplicates within itself by platform: Button.tsx/Button.android.tsx, Sheet/Sheet.android and so on (dozens of pairs).
- The two mobile apps (mobile and mobile-nitro) share client-runtime, but the UI is rewritten.
- Configuration/design: two sets of tokens, two sets of translations.

## 9. create-t3-turbo (a starter, not a product)
- apps: expo (Expo 54, expo-router 6, nativewind 5.0.0-preview.2 + react-native-css), nextjs, tanstack-start. packages: api (tRPC), auth (better-auth), db (drizzle), ui (shadcn, web ONLY), validators (zod). tooling: tailwind (shared theme.css), eslint, prettier, typescript.
- Shared: types/validators/tRPC router/auth config/Tailwind theme.css. `@acme/ui` is NOT used in Expo (it is not in expo's deps; there are only @acme/api, @acme/tailwind-config). UI is entirely separate: apps/expo/src/app/index.tsx (172 lines) versus apps/nextjs/src/app/_components/posts.tsx (210).
- Duplicated: the tRPC client and auth client (apps/expo/src/utils/{api,auth,base-url,session-store}.ts versus apps/nextjs/src/trpc/*), screens. Session storage: expo-secure-store instead of cookie.
- The repo is current (last commit 2025-12-11), but nativewind there is on a preview.

## 10. Conclusion (opinion)
1. T3 Code's real strategy: "shared brain, separate faces". Contracts + client-runtime (transport, state, business rules) + DI of platform services are shared, the UI on each platform is written anew natively. Desktop is essentially free, because Electron loads web.
2. They do NOT go the react-native-web / Solito / Tamagui way. With 2 RN clients and a strong bet on native iOS/Android UI (UIKit headers, glass, forks of react-native-screens), a universal UI would get in their way. The price: ~45+ duplicate components, two UI kits, two token sets, essentially 3 different routers (TanStack, React Navigation, nitro navigation).
3. Applicable to us (Qaspa wallet, if it goes web+mobile+desktop): the pattern client-runtime + contracts + platform-service interfaces (storage, secure storage, notifications) and thin per-platform UI is reliable and cheap to maintain for a product with a heavy server/protocol core. Especially for a wallet: cryptography/signing and protocol in one package, secrets through a platform service (expo-secure-store / Electron safeStorage / WebCrypto+IndexedDB). If the team is small and the UI is simple (forms, lists), a create-t3-turbo-like approach would be cheaper: shared api/validators/tailwind-theme, Expo Router + NativeWind (caution: v5 is in preview, see the project rule about pre-release; Uniwind is an alternative, used by T3 Code) and a separate web. Universal UI (RN-Web/Solito/Tamagui) is NOT confirmed in the sources; do not use T3's experience of not using it as an argument.
4. Risks/caveats: the repo is huge and changes fast (Expo 58, RN 0.88 are fresh versions, some deps are file:-tgz forks), the stack cannot be copied wholesale; the "clean" separation is achieved by discipline (lint rules, knip, dependency-graph.test.ts in mobile).
