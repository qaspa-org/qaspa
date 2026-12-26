# A shared UI for the wallet and subsequent applications. Why we check Tamagui v3 first

**21 December 2026 · Research for choosing the architecture · PR #133, starting point `512e4f5d0`**

**Recommendation.** Start the next shared screen on the **styled components of `tamagui` 3.3.3 with our own theme**. For individual details, change the theme and component variants first. In places where a completely custom composition matters, consider `tamagui/unstyled`. Do not enable by default the Tailwind syntax, the optimising compiler, the experimental native runtime or a second set of components.

For a team building several applications, the main gain comes from being able to reuse **already styled controls with behaviour**, change the brand through data and test one public contract. For a single website with a different ordering of priorities the conclusion could be different.

**What gives confidence.** Data from DTCG and Style Dictionary did actually change the colour of a ready button when the brand was switched on web. A nested Select in a Dialog passed the keyboard scenario in Chromium. In a separate SSR experiment `renderValue` fixed the visible label before JavaScript ran.

**What prevents approving it for release.** On the same complex screen in Electron, the check of initial Dialog focus failed at all three sizes. On web and in Electron we got five blocked style elements per size. In the server profile the inline script was blocked too. An independent focus check, localisation of the CSS sources and a real launch of Sheet and Dialog on iOS and Android with screen readers are needed.

This report preserves the reasons for the decision, the alternatives, the observations and the ways to refute the recommendation. It does not start the implementation of the wallet, does not approve a monetary release, a new protocol, a D-item, a package or a CI rule. The date describes a snapshot. For reproduction the versions and the specific build variants below matter.

## How to read the archive

| If you need to | Where to look |
| --- | --- |
| Reconstruct the original requirements and the reasons for changes of preference | Sections 1–3 and the [early proposal](QASPA_TS_WALLET_FRONTEND_STACK_PROPOSAL_2026-12-20.md) |
| Decide where the shared code ends and how to keep the ability to replace | Sections 4–6 |
| Choose the site mode, account for SSR, CSP, desktop cost | Sections 7–9 |
| Compare the results of four benches, get versions, numbers, negative controls | [Comparative log A1/A2/B/C](fixtures/ts_wallet_ui_20261221/comparison.md) |
| Look at the layout measurements, the snapshot error, SPA, SSG and SSR | [Web modes and RN Web](fixtures/ts_wallet_ui_20261221/web-modes.md) |
| Look at the check of a real Select in HTML without JS and after JS runs | [Tamagui, label and CSP](fixtures/ts_wallet_ui_20261221/tamagui-ssr.md) |
| Reconstruct the token example from sources and check the assumptions | [DTCG and Style Dictionary](fixtures/ts_wallet_ui_20261221/tokens.md) |
| See how the tokens of two brands changed the background of a ready button | [Tamagui theme and Button](fixtures/ts_wallet_ui_20261221/tamagui-theme.md) |
| Understand which observation would change the choice | Sections 10–11 |

## 1. What is chosen and what is open

| Status | Content |
| --- | --- |
| Owner's direction | Expo + React Native on iOS and Android, React Native Web in the browser and in a local Electron build. A single recognisable design. Several applications with reuse. A separate folder for each component. |
| Owner's choice for design | DTCG JSON and Style Dictionary. In the case of Tamagui, start with styled components under our own theme. Individual unique components may use the unstyled base. Tailwind classes are inconvenient for the owner. |
| Preference for web | Keep the ability to ship an SPA, statically generated pages or a server application. SSR is needed where per-request HTML is valuable. A standalone Electron must not depend on the site's server. |
| Research recommendation | Tamagui v3 first for a single set. Fix `3.3.3` as the reference verified in experiments. The fallback path is RN Primitives with our own styles and selective copies of React Native Reusables. Consider separate web exceptions on a proven defect. |
| Still unknown | How much real code can be shared, ease of upgrades, full compatibility with a strict CSP, quality on real devices, cost in memory, startup and frames, suitability for all controls. |
| Outside the UI choice | Key storage, trusted confirmation, file migration, payment journal, mobile bridge and the decision about real funds. Their own criteria are preserved. |

The history sits next to the [platform handoff](QASPA_TS_WALLET_FRONTEND_RUST_HANDOFF_2026-12-20.md) and the previous experiments. When a frontend repository appears, it is more useful to keep there a short current decision, public contracts, tests and a link to this history. Moving the whole correspondence into several repositories would create diverging versions. For the next project the platforms and scenarios need to be revisited, keeping the portable data and results.

## 2. How the criteria changed

| Stage | Why the option appeared | What changed the assessment |
| --- | --- | --- |
| 19 December. Platform | [General direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md), [platform comparison](QASPA_TS_WALLET_CROSS_PLATFORM_SHARING_2026-12-19.md), [T3 Code](QASPA_TS_WALLET_T3_CODE_ARCHITECTURE_2026-12-19.md) and [styles](QASPA_TS_WALLET_STYLING_STACK_2026-12-19.md) | Shared domain logic by itself does not give a shared interface. Shared components, a native mobile environment and the ability to repeat the solution in other products were required. |
| 20 December. Shell check | RN primitives, StyleSheet and Base UI in the web branch already ran in the [first experiment](QASPA_TS_WALLET_SPIKE_SHELL_EXPO_ELECTRON_2026-12-20.md) and the [continuation](QASPA_TS_WALLET_SPIKE_SHELL_ROUND2_2026-12-20.md) | Base had a head start in the volume of early checks. The [first](QASPA_TS_WALLET_FRONTEND_STACK_CRITIQUE_2026-12-20.md) and [second](QASPA_TS_WALLET_FRONTEND_STACK_CRITIQUE_2_2026-12-20.md) independent reviews helped separate technical launch, security and product readiness. |
| 21 December. Repeat comparison of Ark and Base | Value of React-independent logic, the question of DOM and strict CSP | Both libraries depend on the browser environment. On one screen Ark required fewer CSP settings, Base passed a specific SSR check more simply. Both still have a mobile layer. |
| Ready mobile primitives | At first, developing complex controls ourselves was considered | RN Primitives already combines Radix on web with its own implementations on native. React Native Reusables gives initial styled sources. The cost of our own Zag port cannot be recorded as a mandatory price of React Native. |
| Design of several applications | Ready components, themes, speed of launching the next product and convenience of styling without classes became more important | Tamagui combines these requirements. The preference would be weaker if what mattered most were ownership of the source of every control, system UI or a change from React. |
| SSR and accessibility | Three delivery modes and a check in real states were required | A minimal page passes three exports. In Select the visible label, in portals the focus, in CSP the appearance require their own checks. Exporting JS to a phone does not show that the control will open. |

Old reports keep their original wording. In particular, the early success of Base UI, the subsequent equal-footing comparison A1/A2 and the current priority of Tamagui answer different questions. Later a common scenario was run on all four implementations. A1/A2 passed more steps in Electron, the B run stopped earlier at the control role, C's inside the Dialog. The priority of C reflects the goal of reusing a ready design and native adaptation. It would be hard to choose it on the desktop test results alone.

## 3. What exactly was compared

The notion of "shared UI" has several meanings. **One API** means that a screen sets a value and receives an event in the same way. **Shared behaviour code** implements the same state transitions. **Shared appearance** comes from theme, tokens and composition. **A shared renderer** would mean the same display technology. For our task the first three properties matter. DOM, UIKit and Android Views work differently with text, focus, input and accessibility.

| Candidate | What can be reused | What work remains with the team | When it wins |
| --- | --- | --- | --- |
| **C. Tamagui v3** | Ready React components, theme, typed properties, variants, popup adaptation into Sheet | Learn styles and portals, limit dependence on the vendor, check versions and CSP | A repeatable branded set is needed on several platforms at once, and there is willingness to stay in React |
| **B. RN Primitives + Reusables** | Primitive API in React Native, styling sources from a registry | Update the copied code and check its semantics, choose styling, maintain fixes | Owning the markup and styles of each component is more beneficial, the system layer of Tamagui gets in the way |
| **A1. Base UI + mobile implementation** | Behaviour of complex React web components, full control over styles | Maintain two implementations, compare state and focus, maintain CSS for CSP | A specific web function or SSR is more convenient via Base, and a mobile control already exists |
| **A2. Ark UI / Zag + mobile implementation** | Reuse of logic in different web frameworks, headless composition | Besides the second adapter, account for DOM effects, collection types and positioning after SSR | A high-quality web control or reuse of web behaviour outside React is needed |
| **Dunky** | A separate Dialog state-transition layer, a shared DOM part and a separate React Native host | Missing controls, design integration, evidence on devices | The real catalogue expands and identical behaviour of complex combinations is confirmed |

### 3.1. What Tamagui gives and what we pay for it

[Styled and unstyled components](https://tamagui.dev/styled-ui/intro) are available for React Native and React web. For Radix and Base the main value is concentrated in the behaviour of web controls. Tamagui additionally sets a system of styles, themes, sizes and responsiveness. For the owner this is a way to get a ready initial form and change the design gradually. The word headless here describes one of the ways of use.

1. **Start with the styled variant.** A typical button gets a semantic variant, state and action. Colours, spacing, radius, typography and focus come from the common theme. A brand change does not require a new button.
2. **Then check variants and compound parts.** A unique icon, layout or indicator can often be expressed without replacing the whole structure. [Select](https://tamagui.dev/styled-ui/select) and [Dialog](https://tamagui.dev/ui/dialog) consist of parts that can be controlled.
3. **Apply `tamagui/unstyled` selectively.** In the installed `3.3.3` this export exists and re-exports `@tamagui/ui`. For a chosen control, the available parts must be checked and sizes, focus, states and contrast verified again. A separate `unstyled` prop and importing the set without styles should not be considered interchangeable without checking. See the [release manifest](https://github.com/tamagui/tamagui/blob/v3.3.3/code/ui/tamagui/package.json).
4. **Resolve complex divergences inside the component folder.** Adding a second set to the whole project for the sake of one menu will increase the number of themes, providers, portals and checks. First establish the cause on a minimal example.

`@tamagui/tailwind` is not required for the chosen components to work. The team has an explicit preference for typed properties and themes. We did not measure the expressiveness of the two syntaxes. Mixing them in the public API would give two ways to describe one and the same visual contract.

[Release 3.3.3](https://github.com/tamagui/tamagui/releases/tag/v3.3.3) is published as a regular release. The [v3 description](https://tamagui.dev/blog/version-three) separately singles out an **optional beta runtime** for Fabric with Nitro Modules, RN ≥ 0.82, special compiler output and a native rebuild. Having a suitable RN version number does not confirm compatibility of the whole build. The [compiler](https://tamagui.dev/docs/intro/compiler-install) is optional. Measure the standard path first. Later compare separately the compiler, [animation drivers](https://tamagui.dev/docs/core/animation-drivers) and the accelerated runtime, keeping the ability to switch them off. One cannot promise an advantage in FPS, startup or app size from a version announcement.

There are two more practical costs. First, the [Expo settings](https://tamagui.dev/docs/guides/expo), React, Metro and type packages form a compatible group. Even for `3.3.3` there were [fixes of Metro paths and declaration imports](https://github.com/tamagui/tamagui/releases/tag/v3.3.3). In our SSR bench an export with two dependency trees completed, and the first request crashed on a hook. On a clean install one must watch for a single instance of React per renderer and the identity of provider and context, including portals.

Second, for reuse in different products one should separate the [open code under MIT](https://github.com/tamagui/tamagui/blob/v3.3.3/LICENSE) from the [Pro terms](https://tamagui.dev/pro-license). We propose to take open packages and our own components into the shared library. If Bento or Takeout material is needed, check separately the licence for that material, the number of projects and whether distributing the sources is permitted. Including such a template in a shared public package is not envisaged.

### 3.2. RN Primitives, Radix, Reusables and Base UI

**Radix Primitives and Base UI** are two independent headless libraries for React on web. They cover similar tasks of managing states, focus and semantics. The overlap of capabilities is visible on the example of [Radix Select](https://www.radix-ui.com/primitives/docs/components/select), [Base Select](https://base-ui.com/react/components/select) and [Base Combobox](https://base-ui.com/react/components/combobox). The APIs and sets of parts differ.

[RN Primitives](https://rnprimitives.com/) chose Radix for web themselves. In the examined Select and Dialog the chain looks like this.

```text
screen → our Select → adapted Reusables code (optional)
                     → RN Primitives Select
                        ├ web and Electron → Radix Select → DOM
                        └ iOS and Android  → own code on React Native
```

Radix does not execute the mobile Select. Base UI is not one more switchable backend of RN Primitives. Moving to Base means a different web implementation under our API. [Reusables Select](https://reactnativereusables.com/docs/components/select) and [Dialog](https://reactnativereusables.com/docs/components/dialog) use the corresponding RN Primitives. For a simple button Pressable is enough. One cannot judge the whole registry by the dependency of a few controls.

**Practical role of Reusables when choosing B.** Get a specific version of the needed component from the registry, preserve provenance and licence, adapt markup and states, embed our own tokens and maintain a local copy. Compare the price of this work with composing the primitive directly. Connecting Uniwind or NativeWind for the sake of one copied button is hard to justify with the chosen syntax. Our own markup on top of the same primitive will not fix a defect if it is in the primitive itself. In the [repeat of B on Linux](fixtures/ts_wallet_ui_20261221/comparison.md) even a local role fix and permitting the known CSS removed only part of the remarks. The nested Select remained a problem, so the fallback option also needs checking.

The strength of RN Primitives is a consistent API between environments. Completeness should be assessed per specific component. For `@rn-primitives/select` 1.5.2 it is worth separately checking the passing of `disabled` from Root to Trigger and scrolling a long list on native. The presence of Viewport or ScrollButtons exports by itself does not confirm Radix behaviour. These are questions from reading the implementation. These failures were not observed on a device, since the scenario has not been run yet.

### 3.3. Why Ark UI deserved a repeat check

[Ark UI](https://ark-ui.com/docs/overview/about) uses [Zag](https://zagjs.com/guides/framework-adapters) machines. For switching the web framework it matters that the machine is not tied to React. For moving from the browser to React Native one more property is needed — independence of the logic from the DOM. The Select machine contains element retrieval, focus handling, observers and positioning. This layer cannot be reproduced merely by replacing JSX or the `onClick` handler with `onPress`.

The sources on the developers' intentions have become more precise. An [Ark discussion](https://github.com/chakra-ui/ark/discussions/2975#discussioncomment-10930886) explains the role of the DOM. The [Zag author's answer of 24 March 2026](https://github.com/chakra-ui/zag/discussions/116#discussioncomment-16297410) directly states there were no plans for React Native support at that time. It is more informative than the early hypothesis of 2022. Looking through public options we did not find a maintained full port of these controls for RN with comparable examples and checks. This is a limited search result; future changes are worth checking again.

**Where the talk of tens of thousands of lines came from.** In a [Zag snapshot](https://github.com/chakra-ui/zag/tree/81b1f710e30a1cf8a5904d226f66243b181e5f58/packages/machines) the physical lines of three files per component in `packages/machines/<name>/src` were counted. The count includes comments and empty lines, excludes shared packages and tests.

| Component | `*.machine.ts` | `*.dom.ts` | `*.connect.ts` | Sum |
| --- | ---: | ---: | ---: | ---: |
| [Select](https://github.com/chakra-ui/zag/blob/81b1f710e30a1cf8a5904d226f66243b181e5f58/packages/machines/select/src/select.machine.ts#L532) | 885 | 28 | 508 | 1 421 |
| Dialog | 277 | 51 | 124 | 452 |
| Popover | 377 | 38 | 169 | 584 |
| Combobox | 1 184 | 43 | 479 | 1 706 |
| **Total** | **2 723** | **160** | **1 280** | **4 163** |

One cannot take just the 160 lines from the `dom.ts` files and consider the rest of the code portable. Nor can one multiply 4 163 by the number of controls to get an estimate. The earlier range of **15–35 thousand and more lines with tests** was a rough guess for our own full port of 15–20 controls with long-term support. It is a scenario estimate with low accuracy. For Tamagui, ready RN Primitives and separate web adapters nothing justifies such a volume. When estimating further work it is more useful to count local adapters, the volume of copied parts, the number of patches, individual accessibility scenarios and the cost of the next upgrade.

### 3.4. What is interesting about Dunky

[Dunky UI, snapshot `6584b8a`](https://github.com/dunky-dev/ui/blob/6584b8a3e51ee8e9353ccc0dfa6d4e1826c564db/ARCHITECTURE.md) and the [separate machine runtime `fef1012`](https://github.com/dunky-dev/state-machine/tree/fef1012789b027ece11188e91ae8836d413909ff) offer a rare combination of two independent axes of reuse. The closest analogue in working with frameworks is Zag. In a common interface for RN and web RN Primitives is closer. Tamagui Adapt solves the adjacent task of changing the presentation on a different size or input type.

| Layer in Dunky | Example with Dialog | Benefit |
| --- | --- | --- |
| [Common core](https://github.com/dunky-dev/ui/blob/6584b8a3e51ee8e9353ccc0dfa6d4e1826c564db/packages/core/dialog/SPEC.md) | State, close request, controlled mode, ability to reject a request | Checks of closing rules can run without a browser and a phone |
| [DOM part of Dialog](https://github.com/dunky-dev/ui/tree/6584b8a3e51ee8e9353ccc0dfa6d4e1826c564db/packages/dom/components/dialog) and utilities | Escape, sequence of actions on close, focus trap, scroll lock | React and Solid reuse the browser work, differing in subscription and lifecycle |
| [React Native](https://github.com/dunky-dev/ui/blob/6584b8a3e51ee8e9353ccc0dfa6d4e1826c564db/packages/native/dialog/SPEC.md) | Modal, `onRequestClose`, Android Back, `accessibilityViewIsModal` on iOS | The platform keeps its own mechanisms, and the decision to close is taken by the same core |

In native `closeOnBack` is on by default, in core it is off. There are no Forward events on a phone. The native implementation immediately reports completion of the exit phase, while a browser may wait for the transition to end. Shared state transitions do not yet guarantee the same sequence of visible events or focus return. The [native tests](https://github.com/dunky-dev/ui/blob/6584b8a3e51ee8e9353ccc0dfa6d4e1826c564db/packages/native/dialog/tests/dialog.test.tsx) and the specification were studied from the sources. We did not run this project on a device.

In the verified revision, of the actual components in core there is Dialog. Mentions of future primitives in structure examples do not equal a delivery of Select or Combobox. Dunky is independent; it cannot be considered a way to connect the existing Ark UI to RN. For our library the portable principle matters. First define the invariant "cancel preserves the selection", then define which event on each platform expresses cancel and who returns focus. Building our own machine engine is not required for this.

### 3.5. Other approaches considered

| Option | When useful | Why priority is lower for this task |
| --- | --- | --- |
| [Expo UI Universal, SDK 58](https://docs.expo.dev/versions/v58.0.0/sdk/ui/universal/) | One interface over SwiftUI, Compose and web. The system [Picker](https://docs.expo.dev/versions/v58.0.0/sdk/ui/universal/picker/) is especially interesting | Platform differences are built into the design. Not all modifiers are shared. The list viewed has no universal Dialog. A good targeted candidate for a system action |
| [gluestack-ui v5](https://gluestack.io/blogs/gluestack-ui-v5-stable-release) | Components for RN and Expo | v5 announced the end of support for the Next.js and universal monorepo adapters. Expo web support must be assessed separately. A separate check of shared SSR and styles is needed |
| [HeroUI Native](https://heroui.com/en/docs/native/getting-started/quick-start) and [React Native Paper](https://reactnativepaper.com/) | A ready expressive system for native or Material Design | In the first case compatibility of the web and native APIs still has to be confirmed, in the second the price of departing from Material assessed. There is no identical bench |
| [Capacitor](https://capacitorjs.com/docs) | One DOM interface with native plugins. Then Ark or Base cover more target screens | The mobile interface stays in a WebView. The owner preferred RN for native interactions. Native permissions, keyboard and accessibility require checks in both approaches |
| [Flutter](https://docs.flutter.dev/resources/architectural-overview) | A high degree of control over rendering and its own widget set | A change of language, stack and way of working with web pages. We did not run a comparative stability test of Flutter and RN, there are no grounds to promise a winner |
| Another desktop container | May change the delivery size, host API and engine choice | The owner kept Electron. Replacing it with Tauri does not solve the question of a shared mobile Select. See the [shell comparison](QASPA_TS_WALLET_NITROUI_AND_RENDERER_ALTERNATIVES_2026-12-20.md) |

**Maintenance signal at the snapshot date.** [Tamagui](https://github.com/tamagui/tamagui), [Reusables](https://github.com/founded-labs/react-native-reusables) and [RN Primitives](https://github.com/roninoss/rn-primitives) recorded respectively 14 344, 8 767 and 947 stars. By GitHub GraphQL `defaultBranchRef.target.history(since, until).totalCount` over the window 22 September 00:00 UTC – 21 December 00:00 UTC 2026, 641, 5 and 0 commits were obtained. The count depends on monorepository structure, merge method, history and period boundaries. It does not take into account unmerged changes, quality of responses and the number of closed regressions on our version. A more active project at once brings improvements and increases the volume of changes to check. On upgrade it is more important to check the fix of our specific defect.

## 4. How to organise shared components

[Expo Router](https://docs.expo.dev/router/introduction/) is responsible for routes. [React Native Web](https://docs.expo.dev/workflow/web/) renders RN components into the DOM. In the browser ordinary text, CSS, links, fields, keyboard and the accessibility tree are available. The full quality of a site depends on the semantics set by the application. If needed, the web part can use a real `form`, `main`, table or link. One giant container of Views with click handlers does not get all these properties automatically.

```text
Application → routes → screens → product components → shared UI library
                    ↘ controllers and data           ↘ theme and tokens
                       ↘ platform ports               ↘ Tamagui by default

Web and Electron     React DOM / RN Web     local Electron capabilities through a separate port
iOS and Android      React Native           system capabilities through native adapters
```

**Reuse boundary.** First Button, TextField, Select, Dialog, typography, spacing and states become shared. A monetary amount with rounding rules, a network address, transfer confirmation and handling of an unavailable wallet belong to the product. A screen receives data and explicitly available actions. Selection, cancel and validation logic imports no DOM, Electron or Tamagui. For platform capabilities there is already a [description of ports](QASPA_TS_WALLET_WALLET_NATIVE_PORTS_2026-12-19.md). For extensions the reference remains the [slot contract](QASPA_TS_WALLET_PLUGIN_SPI_HANDOFF_2026-12-20.md). The choice of UI vendor must not change when an extension is added.

### A folder for each component

A possible layout of the future project, without a requirement to create all these files in advance. For Button `index.ts`, the implementation and a test are enough. Select may get more parts.

```text
components/
  Button/
    index.ts
    Button.tsx
    Button.test.tsx
  Select/
    index.ts
    Select.types.ts
    Select.tsx
    Select.test.tsx
    Select.examples.tsx
  Dialog/
    index.ts
    Dialog.tsx
    Dialog.test.tsx
```

If two implementations are needed, `Select.web.tsx` and `Select.native.tsx` are created inside Select, and the entry point stays the same. On Electron the web file is used first. Platform specifics are needed only where behaviour really diverges. It is important to check file resolution in Metro, TypeScript, the server build and tests. The previous `tsc --traceResolution` showed that different configurations may choose one declaration even with different implementations.

**We design only our own small contract.** An example for a controlled single selection on a new screen, without a claim to universality for all forms.

```ts
type Option = Readonly<{ id: string, label: string, disabled?: boolean }>

type SelectProps = Readonly<{
  label: string
  value: string | null
  options: readonly Option[]
  onValueChange: (id: string) => void
  disabled?: boolean
  error?: string
}>
```

- The ID is stable when language and sorting change. The user sees a localised label. Two identical captions do not make IDs interchangeable. With asynchronous loading the initial label must be available under SSR, or the interface explicitly shows loading.
- Moving the highlight does not yet commit a value. Confirming another available item creates one event. Cancel, a disabled item and re-selecting the previous value do not produce a repeat operation. If the previously selected ID disappeared, show an application-defined state and do not silently substitute the first item.
- The adapter's task is to tie together heading, error, hint, role, focus management and the `renderValue` needed for SSR. DOM events, Ark collections, `Select.Item`, Tamagui styles, a Sheet reference or a special Radix type do not leak outside.
- In a form for web, check separately the actual submission of the value, `name`, reset, disabled fields and an accessible label. In Tamagui the custom Select and `native="web"` use different mechanisms. The latter means an HTML `select` in the browser. The native iOS Picker is not selected by this property.
- Do not export hundreds of properties of each vendor and do not create our own universal layout engine. For replacing a library it is more reasonable to have a dozen meaningful contracts with examples than our own copy of its internal API. Tokens, test scenarios and controllers are portable beyond React. TSX, React hooks, contexts and specific elements will have to be adapted.

## 5. Brand appearance and native differences

A native implementation allows drawing our own card, button or Sheet by means of RN. The system look is needed only where it deliberately improves interaction. What is valuable for us is identical labels, meaning of colour, order of actions and way of cancelling. Font metrics, gestures, virtual keyboard, Back, system areas and focus return may justifiably differ.

[Adapt](https://tamagui.dev/styled-ui/adapt) allows moving content between presentations when conditions change. For the Select under test on a small touch screen the path `Adapt → Sheet → Adapt.Contents` was chosen. On web with a pointer we expect a list at the field. The conditions "narrow window" and "has touch" are different. Check a tablet with a keyboard, a laptop with a touch screen, rotation and width change with the list already open. Do not conclude that Sheet is the only possible path in all versions. For portals it is important to check who owns state, theme and stacking order.

**An architecture-sensitive check.** Open an ordinary Dialog, then a Select inside it. Move to another item and press Escape or Android Back. Only the inner list closes. The previous ID is preserved. Where applicable, focus returns to the trigger. A repeated cancel is addressed to the dialog and may be rejected by the controller once. Then select an item, change theme or screen size with the dialog open, close it and check focus return, removal of the scroll lock and the absence of a repeated action. On iOS check separately the accessible close action and VoiceOver gestures.

This is exactly where the promises "the same API" and "equally convenient" diverge. An example of the separation in a real application is in Bluesky. In one revision the [web Select](https://github.com/bluesky-social/social-app/blob/76761da56a58e1f8c9ecbe35840ec682f812279e/src/components/Select/index.web.tsx) uses Radix, the [shared native implementation](https://github.com/bluesky-social/social-app/blob/76761da56a58e1f8c9ecbe35840ec682f812279e/src/components/Select/index.tsx) builds the selection from Dialog and radio. This is an example of localising differences. It does not measure the stability or cost of our product.

## 6. Tokens and themes for several products

The [DTCG 2025.10 format](https://www.designtokens.org/technical-reports/) sets the structure of values and references. [Style Dictionary](https://styledictionary.com/info/dtcg/) is used at build time. The source data has one owner. For web consuming pure CSS, CSS variables can be created. For the Tamagui and RN theme a typed output is needed. If both CSS and Tamagui record different values for one token, the generator or the theme selection should be fixed, not two palettes synchronised by hand.

| Level | Example | Responsibility |
| --- | --- | --- |
| Value | Brand palette, spacing, radii | Raw colours and sizes. Not tied to a component name |
| Meaning | `surface`, `text`, `accent`, `onAccent`, `focusRing`, `danger` | A stable background and text pair, meaning of states |
| Component, if needed | Text colour of the primary button when pressed | A local exception if the semantic set is not enough |
| Output | CSS and TypeScript data imported by the theme | Units, names, references, key uniqueness and checking of supported types |

| Axis | Values | Application rule |
| --- | --- | --- |
| Brand | Qaspa / second product | Chosen by the application. A brand change does not require a copy of screens |
| Theme | Light / Dark / System | System resolves to a concrete palette. Align the first HTML and the first client frame |
| Contrast | Default / High | A readable base variant is mandatory. Take the system signal into account when present, otherwise provide an understandable choice |
| Motion | Default / Reduced | Reduce non-essential motion, keep feedback and completion of transitions |
| Density | Comfortable / Compact | Change spacing without losing touch area, text scaling and visible focus |

These are independent parameters; they need not be turned into five mandatory switches. Small changes such as Reduced can be set by animation policy. Do not generate by hand a copy of the whole theme for each combination. In the first check, limit to two brands and two palettes. For alignment with designers, define in advance the sync direction, types, units and an example that survives export and reverse import. A tool's JSON support does not guarantee lossless transfer of complex modes, names and references.

### What actually passed

1. [Experiment with token sources](fixtures/ts_wallet_ui_20261221/tokens.md). Style Dictionary 5.8.1 produced eight files for Ocean and Forest in light/dark. Keys, values, references, numeric sizes and the contrast of the ordinary text/background pair 21:1 were checked. A narrow set of opaque sRGB and px was used, non-overlapping groups were merged by hand. Arbitrary composite tokens, the full Resolver specification, typography and import from a design editor were not checked.
2. [Separate integration with Tamagui](fixtures/ts_wallet_ui_20261221/tamagui-theme.md). The four resulting TS dictionaries were connected to `createTamagui`. An ordinary Button got its background from `$accent`. In Chromium the original Ocean Light showed `rgb(0, 102, 204)` both without JS and after launch. Four clicks went through all names and returned to the initial theme. For Forest the background became `rgb(0, 153, 51)`. There were no page errors. This is an actual link between the generator and a ready component in one web export.
3. Both variants of one brand have the same accent. By this button one cannot prove the change of other light/dark colours, readability of the caption, portal switching or the absence of a flash of the wrong theme. The 21:1 measurement from the first experiment does not apply to the button text. The next check must measure the resulting pair `accent/onAccent` in a real element and a separate background changing on mode switch. Strict CSP was off in the theme experiment.

### Why text on accent needs its own token

By the [WCAG 2.2 formula for normal text](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html), **hypothetical** contrasts of two opaque backgrounds from the example were calculated. Each sRGB channel is converted to linear form, luminance L is obtained with weights 0,2126 / 0,7152 / 0,0722. The ratio equals (L light + 0,05) / (L dark + 0,05). The comparison with 4,5 is made before rounding.

| Background | With white text | With black text | Conclusion for an ordinary active caption |
| --- | ---: | ---: | --- |
| Ocean `#0066cc` | 5,57:1 | 3,77:1 | Of the two, white fits |
| Forest `#009933` | 3,75:1 | 5,60:1 | Of the two, black fits |

With the same white caption the second palette does not reach 4,5:1. If one always takes black, the first palette does not reach the goal. This is a concrete argument for the token pair `accent` and `onAccent`. The table does not report the colour actually chosen by the engine for the caption. The real states hover, pressed, focus, disabled, semi-transparent overlays and text size are checked separately with the applicable criteria.

The accessibility references are [WCAG 2.2 AA](https://www.w3.org/TR/WCAG22/), including [non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html), and [WAI-ARIA APG](https://www.w3.org/WAI/ARIA/apg/) as a guide for the behaviour of web controls. [Media Queries Level 5](https://www.w3.org/TR/mediaqueries-5/) has Working Draft status at the snapshot date. Take into account the actual support of `prefers-color-scheme`, `prefers-contrast` and `prefers-reduced-motion`. On native use the signals available on the device, described in [AccessibilityInfo](https://reactnative.dev/docs/accessibilityinfo) and [useColorScheme](https://reactnative.dev/docs/usecolorscheme), with a fallback for unavailable signals. A zero axe result on a closed screen is not an accessibility certification.

## 7. Three site modes, one set of screens

[Expo Router](https://docs.expo.dev/router/web/server-rendering/) describes stable SSR from SDK 58. This is a statement about the router. The [Tamagui SSR](https://tamagui.dev/docs/core/server-rendering) check and the [Next.js guide](https://tamagui.dev/docs/guides/next-js) help choose what to test but do not replace an Expo export. The mode is determined at build time; artifacts and hosting rules are separate.

| Profile | What is shipped | Where preferred | Condition |
| --- | --- | --- | --- |
| `single` | HTML shell, JS and resources. An SPA can be served statically | Local Electron, an interactive application without server HTML | A direct request and reload of an application address return the shell. A missing JS/CSS file does not get HTML |
| `static` | [HTML of known pages](https://docs.expo.dev/router/web/static-rendering/) and resources generated in advance | Public catalogue, documentation, marketing pages | Set the parameters of static routes, URL rules, behaviour of unknown addresses and the rebuild policy |
| `server` | Client assets and a separate server handler | Public data that needs fresh HTML per request | A server is needed. Do not serve server files as client files. Isolate requests and cache |

In the [two-URL experiment](fixtures/ts_wallet_ui_20261221/web-modes.md) one and the same RN screen was built three times. For `single` both addresses showed data after JS. For `static` only `blue` was known at build time, direct `red` returned 404 on the chosen file host. For `server` both values were already in the HTML. In all five successful cases click and reload worked. The screen was minimal. The same assessment for the whole Tamagui catalogue cannot be derived from these results.

### Boundaries worth setting in advance

1. The route level is responsible for the data source. [Expo loaders](https://docs.expo.dev/router/web/data-loaders/) are provided for `static` and `server`; in static mode there is no request object. The shared screen accepts a public model as data and does without a mandatory server loader. For an SPA client-side loading is possible, for a standalone application a local adapter. The existence of a route on the server does not make it available in an offline SPA.
2. [`+html` and the root markup](https://docs.expo.dev/router/web/static-rendering/) have a special server lifecycle. Shared providers live in the root layout. One cannot count on `+html` mounting a React provider on the client or performing initialisation of the desktop bridge.
3. State is created separately for each request. In one old screen the two-argument [`useSyncExternalStore`](https://react.dev/reference/react/useSyncExternalStore#adding-support-for-server-rendering) gave `Missing getServerSnapshot`. A diagnostic third argument with a public initial state returned `editing`. In a working version the first client state must match the server one. Checking two controller instances is not enough to prove isolation of concurrent requests.
4. The first render does not read `window`, system settings, a local profile or screen size synchronously on the server. Express responsive web layout through CSS where possible. For SSR, set reproducible theme, locale, formatting, IDs and labels of selected items in advance. Check the source HTML, the page without JS, the first frame and the state after JS runs separately.
5. A public route receives only public input data. For a local private form the server can return a neutral shell. Do not pass local wallet data into the URL, HTML, serialised loaders, CDN cache or server log. Electron, the mobile bridge and signing access must not get into the web dependency graph. A standalone Electron runs local resources regardless of the site's availability.
6. If incompatible server functions are needed, move out only the entry points and loading methods. Do not duplicate the whole interface. The promise "switch a flag without any changes" stops working when some routes require a fresh server response and for others the parameters are not known in advance.

### What the real Select test changed

In the Tamagui SSR bench, without an explicit display of the value the user saw the technical ID `one` before JS. With an explicit `renderValue` the label `QSP` appeared in the real control. It matched in the source HTML, without JS and after client loading. Selecting `Test token` worked. The static line above the field in the first bench was not used as proof of the Select label. Preservation of the same DOM node on hydration was not measured separately. [Versions, source fragments, commands and checksums](fixtures/ts_wallet_ui_20261221/tamagui-ssr.md).

## 8. Strict CSP as a verifiable property of a specific build

[Content Security Policy](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/CSP) determines what the browser allows to load or execute. For this choice it is essential to separate scripts, `<style>` elements and [`style` attributes](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/style-src-attr). Allowing one element by hash does not permit an arbitrary attribute. Styles that the engine changes through CSSOM also need observation. A zero-length violation log does not guarantee full control over all visual changes.

| Observation | What follows from it |
| --- | --- |
| In the old Electron shell under an experimental policy there were 332 RNW rules and zero events | One experiment is described. The saved standard launch kept `unsafe-inline`, and the old script only printed metrics |
| On the aligned SPA screen Ark gave zero events. Base blocked 376 bytes of style. After `disableStyleElements` and external CSS there was no blocking | [CSPProvider](https://base-ui.com/react/utils/csp-provider) controls Base insertions. It does not change the Electron policy and does not fix all page styles |
| On separate Electron builds Tamagui had two events, Reusables three. With exact hashes in the repeat there were zero. With a wrong hash the buttons still worked | For unchanging bytes there is a narrow way of permitting. The result must not be carried over to another build, system scrollbars, theme or SSR |
| On Tamagui SSR under an own-origin-only policy the appearance of the button changed, while selection kept working | Also check computed styles, geometry, visibility and CSS loading. The presence of interactivity is a weak criterion |
| In the SSR probes of Ark and Base, among other things the built-in Expo bootstrap was blocked | First separate the common Expo layer from the styles of a specific library. Replacing Tamagui by itself will not solve the server policy problem |

**The next experiment to separate causes.** From one clean install and one route, prepare four variants. The first is Expo and RNW without a UI provider. The second with a theme and Button. The third adds Select, the fourth a nested dialog and brand switching. Capture real headers, bytes of inline elements, creation source and events from the very start. Compare CSS before JS, after JS and after opening portals. Check a repeat with a rejected element to make sure the test really detects blocking.

[TamaguiProvider](https://tamagui.dev/docs/core/tamagui-provider) provides `disableInjectCSS`. It makes sense to check separately emitting the configuration CSS in advance into an external file and handling the styles added by a specific widget. Disabling injection without delivering the rules themselves is not enough. For changeable server HTML, investigate router-supported emission of a dynamic nonce per response; for an unchanging artifact, hashes of reproducible bytes. A constant nonce in an SPA does not solve this task. Account separately for style attributes and bootstrap. Joint support of these modes is not yet proven.

Compare the local Electron SPA, the ordinary SPA, the static page and SSR independently. If strict CSP fails only with SSR, isolate this profile while keeping a suitable verified path on other platforms. Do not add a global `unsafe-inline` as a way to get a green result. The specific numbers and differences between runs are collected in the [check log](fixtures/ts_wallet_ui_20261221/comparison.md).

## 9. Desktop and the Expensify lesson

Electron runs a local version of the same DOM interface. The shared Chromium engine makes joint use easier. Window focus, system keyboard shortcuts, menu, lifecycle, updates and OS permissions still belong to a separate environment.

**A practical warning from the comparative experiment.** On one screen with 20 options, an ordinary and a nested Select, a disabled control, a field error and a theme, Tamagui passed the checked sequence of interactions in Chromium. In Electron at three sizes it stopped at the focus check on opening the Dialog. This reproduced for a hidden and a shown window. There were also five `style-src-elem` blocks at each size on web and desktop. Clicks working under previously added hashes related to another, smaller example. The [comparative log](fixtures/ts_wallet_ui_20261221/comparison.md) separates the early results from the later experiments.

An important detail of the test: focus was checked once after waiting for the dialog and an axe scan. Activity of the native window and the time of a possible later focus move were not measured. Before localisation the defect cannot be attributed to one library. It is still too early to promise that Electron will do without exceptions in complex controls.

### What happened at Expensify

In [commit `44647e3`](https://github.com/Expensify/App/commit/44647e3f697237bba368280d70930b82d52813e5) itself there is almost no explanation of the decision. The claim "there are no public reasons" is refuted by the [team's task to decommission the Mac client](https://github.com/Expensify/App/issues/75198). It weighs development and testing costs against low demand for desktop and describes the move to web. This is a product reason. It does not imply a technical failure of Electron or React Native.

- One commit touched 126 files, +84 / −5 749. Of the removed lines, 2 890 are in `desktop/package-lock.json`. A count of files with a platform suffix gave 29 desktop variants of about 741 lines, six of them in the component tree. A significant share of the costs relates to integrations, build and environment.
- The [full PR 79019](https://github.com/Expensify/App/pull/79019), merged on 7 January 2026, has different boundaries. It has 196 files, +144 / −10 427. The statistics of a PR and of its commit must not be added. A page about end of support already existed after the [previous PR 77045](https://github.com/Expensify/App/pull/77045). The presence of its name in the removal diff does not mean a stub was created in this commit.
- Separate tasks were desktop authorisation, downloads, notifications, popup positioning, window title, build, updates, macOS entitlements. Not all are needed by a wallet. We have our own reason to have an installed application — local integration with Rust and the OS. If the value of local functions disappears, the economics of a separate delivery should be revisited.

**Consequence for the project.** Keep a single renderer everywhere web fits. Limit desktop branching to application ports and identified control divergences. Include in the release price packaging, signing, updates, tests with a regular window on macOS, Windows and Linux. Record the number of own desktop implementations, manual QA per release and the number of bugs on one platform only. Assess cost growth together with usage of the functions that require desktop.

### Trust boundary

The [Electron recommendations](https://www.electronjs.org/docs/latest/tutorial/security) and the [shell analysis](QASPA_TS_WALLET_CRITICAL_T3_ELECTRON_RNWEB_2026-12-20.md) need to be considered independently of the visual library. A local renderer with a limited capability API, context isolation and IPC checking is separate work. A site must not be loaded into a privileged shell as an interchangeable replacement for a local build. The absence of CSP violations does not turn a React modal into a trusted confirmation.

For context there remain the [platform signing options](QASPA_TS_WALLET_SIGNING_PLATFORM_OPTIONS_2026-12-20.md), [core embedding](QASPA_TS_WALLET_WALLET_CORE_EMBEDDING_2026-12-20.md), the [napi-rs and Electron experiment](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md), the [UniFFI experiment](QASPA_TS_WALLET_SPIKE_RUST_UNIFFI_MOBILE_2026-12-20.md), the [confirmation design](QASPA_TS_WALLET_CONFIRM_FLOW_DESIGN_2026-12-20.md). The owner limited D1 to networks without real funds. For a monetary desktop there is a separate target D2. The result of an isolated Devnet send or of a system dialog does not prove the binding of consent to a plan in all branches. On mobile, an experiment with an empty profile cannot be considered sending a payment from a device. This series of UI trials did not check signing and did not change these decisions.

## 10. What remains outside the successful demonstrations

The pinned versions relate to separate experiments. They do not describe a single approved lockfile of the whole platform.

| Area | What could be checked | Reason to repeat |
| --- | --- | --- |
| Expo 58.1.4, Router 58.1.1, React/DOM 19.3.0, RN 0.88.2, RN Web 0.21.4, Electron 45.8.2 | Exports, shared web routes, separate Electron checks | Import resolution, events, focus and portals depend on the target. Electron uses its own environment, ordinary build Node differs |
| [TypeScript 7.1.2](QASPA_TS_WALLET_SPIKE_TS7_2026-12-20.md) | Type checks, Expo configuration and a number of builds passed. Typed routes caught a wrong address | In these experiments Expo Doctor expected `~6.0.3`. Suppressing the warning does not change the support matrix. Some tools expect the old JS API or TS <7. A clean install and upgrade require their own check |
| [Oxlint 1.98.0, oxlint-tsgolint 7.1.2000 and Jest 30.5.2](QASPA_TS_WALLET_SPIKE_TS7_OXLINT_NATIVE_2026-12-20.md) | Comparison of rule lists, deliberate errors and a pass over the sources of a small spike. Real remarks were found in it | A match of rule names does not prove semantic parity. There are gaps in RN-specific, RN accessibility, import and own type-aware rules. Do not rely on DOM lint for mobile accessibility. The checked ts-jest has a peer conflict with TS 7 |
| Previous iOS/Android builds of the shell | There were separate successful native builds and launches of early variants | The success of the old shell does not extend to the new Sheet and Portal. For B/C, JS export was checked later, real UI on a phone remains open |

### A check plan able to change the choice

The order offers a short path to localising risks. These are recommendations for the next research, not new CI rules.

1. **Isolate the Electron Dialog.** First one button and one Dialog in a shown window, then add portals and a nested Select. Check activity of the window itself and of the document, the actual activeElement, accessible name, focus order before and after animation, Tab, Shift+Tab, Escape, return. Save separately the result with the expected policy and a diagnostic control with working styles. Do not treat non-determinism with an arbitrary timeout. Establish which node must receive focus and whether this requirement is justified for this content.
2. **Check the strict policy on the full screen.** The method of section 8, both themes and both brands, a short window, long scrolling, a negative control. Isolate the price of working with CSP on a common Expo page and the price of a specific component. Do not count a scenario that stopped on an early error.
3. **Run the same screen on iOS and Android.** On a simulator and emulator check layout, keyboard, Sheet scrolling, Back, orientation change, contexts and lifecycle. On devices — gestures, system scale, VoiceOver and TalkBack, reduced motion, safe area and a long list. Restore focus after closing, make sure the background is unavailable to the screen reader with a modal open and available again after closing.
4. **Check web as a site.** Chromium, Firefox, Safari/WebKit, keyboard, 200% zoom, enlarged text, RTL, long translations, slow loading of fonts and labels, system colours. In the old bench at 667×320 and 1024×320 a button was cut off, at 390×400 the bottom navigation covered the status. Check that the whole button is accessible on both axes after scrolling and with the on-screen keyboard.
5. **Check input and state.** In the old example `1,5` gave Invalid amount, the error was an Alert announcement without a link to the field. Fix the rule of the local decimal separator, exclude an unnoticed change of the amount, check paste, caret, focus and announcement. Switching between popup and Sheet, theme change, Back and recovery after interruption must not create a second callback.
6. **Measure the cost of reuse.** Implement a second brand on the same components, perform one package upgrade in a separate copy, repeat the checks from a clean lockfile. Record the number of platform exceptions, manual patches, copied lines and changes in screens. Compare cold start, actual chunk loading, memory, list open time and dropped frames on one device, in release, with the same data set. A widget without working interactivity is not fit to be a rival in a performance comparison.

## 11. When to revisit the recommendation

| Observation | Action |
| --- | --- |
| The problem is only in a field label, a prop, an explicit label or the lifecycle of one wrapper | Fix inside the component and keep the test. Keep Tamagui |
| One web widget consistently loses focus, semantics or position, the workaround requires a fork | On the same screen compare replacing only this widget. For Dialog there are working Base and Ark scenarios. For SSR Select, Base currently has a more direct path. First make sure portals and theme work together |
| The problem relates to HTML emission or Expo bootstrap even on a control page | Solve it at the boundary of the deployment mode. Postpone the choice of widget vendor until localisation |
| Several basic controls require a permanent engine patch, a CSP bypass or duplication on phones | Drop the Tamagui priority. Repeat the same scenario with RN Primitives and local wrappers after a robust accessibility fix. Compare with web adapters A1/A2 |
| The product requires native system selection in one place | Consider Expo UI or a platform Picker in the specific folder. Keep the screen's public contract |
| A new product leaves React or requires another rendering method | Carry over tokens, models and scenarios. Choose the UI implementation again. A React component does not by itself become portable because it is hidden behind an export |

**Bottom line.** At the next short stage it is more rational to establish the causes of the two specific Tamagui divergences and check mobile adaptation than to keep adding candidates. For several products this is the most promising way to quickly get a styled set with our own design. The success criterion is a second brand and the same sequence of actions without copying screens, weakening the policy and permanent patches. If this criterion is not met, a local move to another adapter or a revision of the base remains available.
