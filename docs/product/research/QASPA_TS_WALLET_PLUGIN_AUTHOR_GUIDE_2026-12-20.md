# How to design extensible features and write plugins

A guide for the module owner, the plugin author and the AI agent · 20 December 2026. [Implementation plan and boundaries of the first profile](QASPA_TS_WALLET_PLUGIN_PLATFORM_PLAN_2026-12-20.md). The constructor names in the examples are illustrative. The published EF library and the target tooling are distinguished below.

## First name the change another author must be able to make

A good statement is "add a title check and show its result in an open document without editing the application". It has an owner, an input, a result and a boundary. The wording "give plugins access to the editor" is too broad to choose a contract.

| What the author wants to change | What to open |
| --- | --- |
| The limit of an existing check | A typed setting with value validation |
| An additional rule, tab, menu action, exporter | A separate collection with `add` for each kind of contribution |
| A reaction to a confirmed change | State reading and observation, if the latest value is what matters. Each individual fact needs an explicit event source with defined guarantees |
| Performing an operation on the user's behalf | A narrow owner command with a typed result. A menu contribution may call it if it has access |
| Augmenting or replacing an algorithm | A separate point with `decorate` or `replace`, only if the owner has defined the limits, order and failure behavior |
| A private way of caching, parsing a string or rendering | Keep it inside the module while another author has no independent task for it |

**Design rule.** For every large feature, ask whether another author could add an action, their own kind of result, their own rule or an integration with an adjacent product. Open those boundaries where the expected result can be described and verified. When there is nothing to extend, no empty plugin or special module needs to be created.

## Where to give the author freedom and where to keep the screen shape

**Owner decision.** For every large feature, the team considers future extensions on the client and the server. We build our own additional features through the same points as external ones. The product owner chooses which areas are open. The mere existence of a public command does not require placing a new button on the main screen.

Test an idea with three questions. Which user task does the extension solve? Will the user know who added the element and what will happen on click? Does the main scenario remain convenient on a narrow screen with ten extensions installed? If a useful idea needs more space, give the author its own page with a clear entry point.

| Situation | Suitable option | What stays with the product |
| --- | --- | --- |
| Project overview | Our summary and an external chart in a card collection. A size can be chosen from the supported ones, cards can be hidden and rearranged | Grid, keyboard accessibility, readability, empty-screen state and overflow rules |
| Document editor | A new rule appears in the check results. An action on the selection is available in the context menu | A stable input area, preservation of focus and text, choice of the object to check |
| A large standalone feature | The plugin adds its own analysis page with its own tabs, permitted panels and points for other authors | Navigation, data boundaries and the supported execution mode. An own page does not give access to someone else's DOM |
| Action bar on a phone | Additional commands go into "More". The user can pin the one they need, if the area supports it | Visibility of the main actions and behavior when space runs out. Installing a tenth plugin does not create a tenth button in the header |
| A server rule without its own UI | The check returns a result into the existing summary, the setting is available to the feature owner | Who makes the final decision. The right to warn is separate from the right to block an operation |
| Confirmation of a sensitive action | A preliminary analysis can be opened before confirmation with a separate action | The confirmation itself, the recipient and the material terms always belong to the product. There is no arbitrary extension insertion here |

These are layout examples, not a mandatory list of permitted places. If a future feature does not fit them, formulate its own public boundary. For an open collection, after activation the contribution appears automatically in the permitted area, taking the user's choice into account. For a fixed area there may be no point. Data access, the place in the UI and the right to perform an action are checked independently.

**Acceptance example.** First show the empty screen, then our addition, an external addition and ten elements. Check the keyboard, a narrow screen, hiding, failure of one element, an update without losing focus and removal of the last contribution. The user's hiding persists after an update. In a closed area the contribution is rejected with a reason before registration. For a non-standard idea, check a separate page or a new targeted point without universal access to the markup.

See the [permissions research and Shopify examples](QASPA_TS_WALLET_PLUGIN_PERMISSIONS_2026-12-20.md) and the [independent AI author's path](QASPA_TS_WALLET_PLUGIN_AI_AUTHORING_PLAN_2026-12-20.md).

## What one API for our own and third-party features means

The product provides Review. The "Title rules" plugin adds a check to it and opens its own collection of rules. Our team ships a built-in length check in it. An independent author adds a format check. Both work on one page that knows nothing about their publishers.

The proposed shape of two **separate** declarations. Each author publishes only their own entry. The function and field names in this example are not yet available from npm. The [connection procedure on TEST](QASPA_TS_WALLET_PLUGIN_ACCEPTANCE_2026-12-20.md#1-what-the-author-enters-and-what-the-host-receives) lets you separately check the transitive installation and the joint work of the two rules.

```ts
// The product's built-in package
export const contributions = [
  titleRules.checks.add({
    id: "length",
    value: { label: "Length", message: "Shorten the title" },
  }),
] as const
```

```ts
// An independent package written by a user or their agent
export const contributions = [
  titleRules.checks.add({
    id: "component",
    value: { label: "Component", message: "Specify the component in parentheses" },
  }),
] as const
```

Both packages use one point contract. Their executable parts are bound to the local ID in their own package at build time. The declaration by itself runs nothing. A built-in package can ship with the application. The server part of a user package goes through separate isolation. Its response is one of the permitted outcomes. The screen shows the verified message from the declaration, attributes the source and keeps control over the buttons.

If adding a second check requires editing an `if (pluginId === ...)` condition in Review, then the team has not yet finished designing the point. If a third-party check is refused because it lacks the right to the data, this may be the correct result of applying the policy.

**What exists today.** See the [real EF types and bindings](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/tests/fixtures/packaged-artifact/review-contributions.ts#L1-L20), the [declarations of two different points](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/tests/fixtures/packaged-artifact/review-declarations.ts#L1-L11), the [implementation by an independent author](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/tests/fixtures/packaged-artifact/review-authoring-starter.ts#L1-L13) and the [negative TypeScript examples](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/tests/fixtures/packaged-artifact/review-contract-types.ts#L1-L22). The EF tutorial profile uses different data and permitted operations. For it, the length check settings are limited by the [owner's contract](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/tests/fixtures/packaged-artifact/review-contract.ts#L1-L41). A new profile requires its own verification.

## If you are writing a module that others will extend

1. **Name the owner.** Only the owner changes state, validates requests and determines the outcome. Publish the domain contract separately from the implementation. Include a valid and a rejected example.
2. **Describe the point in one sentence.** "Get the results of independent title checks". State one role, the permitted operations, the input and response types, the number of contributions, the order, the behavior on an empty list, on error and on timeout. Check that the owner can change the internal implementation without authors rebuilding.
3. **Define the data scope.** Who triggers it, which value is available, where the response will appear, what is stored and what is prohibited. Do not pass the whole document if only the title is needed. An optional hint may disappear with an explanation. An error in a mandatory check does not make the document checked.
4. **Choose the assembly method.** For permanent GM links, use declared slots and an ordered `many()`. For a changing composition, the host verifies the declarations and publishes the new composition at the owner. The screen reads an immutable snapshot and observes it within its resource scope. Do not add a second subscription to the source data of the same collection.
5. **Give the author a narrow entry point.** Declare the check command and the returned result. For a separate execution environment, use validated messages, one per action. Functions, the service container and module instances are not passed across this boundary.
6. **Describe evolution.** Fix the ID, revision, example and migration method. Publish a change of meaning as a new binding. Before disabling the old one, check the list of affected installations and offer a compatible path.

### How to split the implementation into modules

| Part | Receives | Returns |
| --- | --- | --- |
| Document owner | User request and document identity | The permitted title value and revision |
| Rule | The title within the bounds of a specific run | Result code |
| "Title rules" assembler | The verified list of rules and responses | Check outcome with the authors indicated |
| Review | Results of the connected checks | Snapshot for the panel, rerun command |
| Panel | Snapshot and command port | Request on user click |

The table shows roles. Allocate a separate GM node where a visible link or a separate lifetime is needed. A local function remains a function. Do not create a reverse dependency from the assembler to the panel. If an extension needs the basic Review API, separate it from the part that assembles extensions. This preserves acyclicity when creating modules.

## If you are writing a plugin

1. Choose the installation, target environment and point. Obtain the **public** contract, its examples and limitations. If there is no point, propose a minimal change to the owner together with a check. For your own plugin, you can declare a new point in your own space on a supported data profile.
2. Specify the declaration, local ID and values. The requirement on the point provider must be visible from the built package. Separate a mandatory link from a useful addition. When the optional task tracker is absent, the local check remains operational.
3. Implement the domain behavior in your module. Fix with examples what counts as a correct result. The example `[BUG] (UI) Empty title` passes, `[BUG] Empty title` requires a component. For an ordinary title there is no remark.
4. Package and verify the exact bytes on TEST. Look at the installation plan, dependency versions and aggregate access. Verify rejection of an incompatible version, timeout and disabling. No dependency on the provider's private implementation.
5. Show the user the result, the boundaries and the effect of an update. When installation is permitted, the host connects the contribution itself. The user can hide the panel or disable the plugin. Hiding the panel does not revoke permissions. Disabling does revoke them.
6. If you make your plugin extensible, repeat the point owner's steps. For an independently used point, ship a separate contract package. An author's build must not pull in your implementation. Do not grant other authors access through your own authority. Access to data and calls is checked for each real executor and destination.

## Good and bad practices

| Good | Bad, and how it gets in the way |
| --- | --- |
| One open collection for rules, another for panels | A shared `onEverything` point hides dependencies and makes the order unpredictable |
| The host places verified contributions according to the area's rules and the user's choice | Numeric priority and import order force authors to compete |
| The plugin requests a change with a command and reads the confirmed state | Writing directly into someone else's storage creates two owners |
| `observe` does not affect the result, `decorate` has an explicit order, `replace` requires one selected provider | The last installed package silently changes the behavior of the others |
| The recipient checks the current permission, even if the button was already visible | A check only at installation time survives access revocation |
| Registration closes together with the generation, the subscription is removed before waiting for tasks to finish | The old version keeps responding and duplicates actions |
| On incompatibility, the dependency, the requirement and the available version are visible | A generic "plugin failed to load" error forces reading the sources |
| The catalog helps find a contract and build a plan | A global registry of live objects turns into hidden access to the whole application |

**Pre-release check.** Give an independent author only the contract and a task to add one more rule. Make sure they could ship and remove their package without editing the application or neighboring packages. During an update, hold the old call, check the stale click and the preservation of the neighboring result. Separately make sure that a new version with expanded access is not activated on the old consent.

The foundations of the modular part are the [Consumer Module Standard](https://github.com/agent-teams-ai/get-modular/blob/276c5d68330c85a8217bea8ed3b2565c5915d5cc/docs/architecture/common-assembly.md#consumer-module-standard) and the [catalog of communication practices](https://github.com/agent-teams-ai/get-modular/blob/276c5d68330c85a8217bea8ed3b2565c5915d5cc/research/module-communication-2026-10/raw/practices/practices-catalog-v2.md). [End-to-end acceptance and evaluation of tools for AI](QASPA_TS_WALLET_PLUGIN_PLATFORM_PLAN_2026-12-20.md) are described in the plan.
