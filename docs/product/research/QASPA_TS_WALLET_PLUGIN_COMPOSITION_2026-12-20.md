# When a plugin itself becomes a platform

20 December 2026. An addition to the [one-API plan](QASPA_TS_WALLET_PLUGIN_EF_MIGRATION_PLAN_2026-12-20.md). The owner's direction is an extensible client and server, own and external plugins, AI assistance, live updates. Boundaries and verification are proposed below. Decisions on a public SPI, on how to execute other people's code and on releasing libraries are open.

**Owner's clarification.** Independently launching an AI-created personal plugin, including server logic, without manual review by the team is part of the goal. Details and the boundaries of the first profile are described in the [platform plan](QASPA_TS_WALLET_PLUGIN_PLATFORM_PLAN_2026-12-20.md). The [author guide](QASPA_TS_WALLET_PLUGIN_AUTHOR_GUIDE_2026-12-20.md) shows a common point for built-in and third-party code.

## What freedom the author gets

An author can add a whole feature and allow other authors to extend it without changes to the application and without agreeing each new plugin with the first team. This needs three different decisions.

- A **module** sets a boundary of responsibility inside a program. It can be changed without a promise of external compatibility.
- A **plugin** can be independently delivered, updated, disabled and removed. It may consist of many modules and deliver different parts for different environments.
- A **public point** is an owner's promise to support a certain behaviour. It may be declared both by the application and by any admitted plugin in its own namespace. Open a point where the permitted changes can be described, the result checked and a refusal explained. The owner does not need to know the authors of future extensions in advance.

Our additional features use the same public path. A feature that requires internal product privileges is to be explicitly marked as internal. For each public promise state the owner, stability, revision, deprecation order and a migration example. Before removal show which installations will lose compatibility. The single EF authoring API allows domain contracts to evolve independently.

[Backstage moves a plugin's own points into a separate library](https://backstage.io/docs/backend-system/architecture/extension-points/). This technique is suitable for independent builds. The [Backstage trust model](https://backstage.io/docs/overview/threat-model/) assumes the operator vets third-party packages and does not isolate plugin code. The ability to install user code on one's own requires separate proof on our side.

## First end-to-end example

1. **Review** adds a review page to the application and a server command that starts a check. It publishes points for checks and result panels.
2. **Accessibility** adds a server check and a panel with results. It publishes its own point for accessibility rules.
3. **Team Rules** adds a team rule, for example a check of button names. The person installs only Team Rules. Before confirming they see both dependencies, the requested permissions and the interface changes. After admission the open page gets the rule without a configuration change or a reload. A separate integration with a task tracker may be absent. The other features of the application keep working.

Each author has only the public contract of the immediate neighbour, test data and verification tools. If Team Rules directly uses a Review command, that is a separate explicit link. Three independent publishers take part in the work. The product has no table with their names.

**Where a cycle arises.** At installation Team Rules requires Accessibility, and that one requires Review. When Review executes it collects Accessibility checks, and that one reads Team Rules rules. For GM, separate the provided base API from the result collector. For example, the base Review module provides document reading, the Accessibility module receives it and the rules, the Review collector receives the checks. With this split no module waits at creation for a future result of its consumer. A static `many()` is fixed in the plan. The live collection and subscriptions are run by the owner within the lifetime of the registrations.

**Where to stop.** The owner publishes minimal data, commands, permitted operations, order and error behaviour. An additional check can be connected automatically after admission. A mandatory check can be replaced only at an explicitly open point with an explicit choice by the installation owner. A crashed mandatory check does not turn the report into a successful one. Two competing replacements produce an explainable conflict. Choosing by installation time is forbidden.

## What the published EF showed

The [EF plan](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/docs/architecture/plugin-delivery-plan.md#L3851-L3899) distinguishes a package dependency, a provider capability, an optional integration, an installation set and a point extension. The [first trial](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/docs/open-decisions/OD-003-module-runtime-and-public-spi-choices.md#L1635-L1661) currently has the status of a proposal.

In the [model](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/packages/artifact-planner/src/features/artifact-planning/model.ts#L1-L44) the `points` list comes from the host. An entry has an ID, a revision and operations. The [planner](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/packages/artifact-planner/src/features/artifact-planning/planner.ts#L123-L181) checks this table separately from the constraints on specific provider versions.

In a [synthetic probe](fixtures/ts_wallet_plugin_chain.mts) the Review 1.0.0 release offers only revision 1, the 2.0.0 release only revision 2. These are the given conditions of the example. Accessibility requires the `add` operation of revision 1. Team Rules requires Accessibility. Unless stated otherwise, both Review releases are permitted.

| What the host passed or the author specified | Result of the published planner |
| --- | --- |
| 1.0.0 selected, revision 1 available | Three packages issued with Review 1.0.0 |
| 2.0.0 selected, the host merged revisions 1 and 2 | Three packages issued with Review 2.0.0, although it does not have the needed point |
| 2.0.0 selected, only revision 2 stated | Refusal with `unsupported-extension` |
| Both revisions, an additional `peer` on a capability marker only on 1.0.0 | With 2.0.0 pinned, refusal. With an explicit choice of Review with a wide range, 1.0.0 is selected |
| Same `peer`, only Team Rules explicitly requested | Refusal with `missing-peer`. A transitive dependency does not count as an explicit choice |
| The Accessibility author narrowed the dependency to `1.x`, without `peer` | When installing Team Rules, 1.0.0 is selected. With 2.0.0 pinned, refusal |

All eight checks passed. In the second row the host deliberately reported extra capabilities. The result shows the limit of planning guarantees. Signatures, code execution, actual admission and UI behaviour were not checked here. The example has one synthetic publisher and placeholder content identifiers.

## What to build in before fixing the API

**Binding to the owner.** For an application point, keep the host facts. For a plugin point, check the confirmed owner and the exact capability set of each release in the target environment. The author chooses a typed point once. The build derives from the contract who provides it and what is required. Check that the declarations match the actual content. A same-named point from another publisher cannot satisfy the requirement.

In EF, when preparing the inputs of the existing solver, intersect the permitted versions of a required provider with the releases that actually offer the needed point, operation and data contract. For several requirements, check them jointly on one release. This will allow choosing a compatible release even if a newer variant does not fit. Do not silently change a confirmed user choice. An optional integration must not install the provider by itself. Separately check the case where the user chooses the provider through `peer`. Keep the host checks on the resulting plan before execution.

A narrow common mechanism belongs to EF. Consumers pass verified facts, EF does not import products, GM or LMU. The upside is one check for different hosts, the price is changing metadata, normalisation and compatibility proofs. A guide figure for a prototype with negative tests is 300–600 lines, without publication, updating all adapters and isolation. Start with an independent check on TEST and a real consumer. Do not add a second solver. Extend the [existing plan](QASPA_TS_WALLET_PLUGIN_EF_MIGRATION_PLAN_2026-12-20.md#4-a-contract-for-many-projects) with this check before the types are frozen.

**Client and server.** One feature may have client and server parts with different update schedules. Publicly describe the compatibility of requests, responses and stored data. Check an old tab with a new server and the reverse combination. On incompatibility the command is unavailable with an explanation. The server itself checks current permissions and data scope. A link with a parent plugin grants no permissions. The installation identifier, data owner, user and code generation have different meanings. A personal view setting does not change the team's common policy.

**Update.** Before applying, show the affected chain and the reasons. On a mandatory incompatibility, keep the working set or propose a joint update. For an optional link, disable only the integration. LMU changes a consistent group within one domain. For different domains, confirm compatibility at the intermediate steps. Check an unfinished job, a late response, permission revocation, a double click, a lost acknowledgement, recovery after restart. An old request keeps its implementation, the recipient re-checks the right to act. On an incompatible data migration, require a verified recovery path or stop the live update. Removing Review while there are active dependencies requires an explicit plan. Data is preserved. [In Qaspa](QASPA_TS_WALLET_SIGNING_PLATFORM_OPTIONS_2026-12-20.md#L41-L43) the production build by default runs with LMU turned off.

**AI work.** Generate from the same contracts a read-only catalogue of the specific product and installation scope. For each point give an example, a schema, permitted effects, limits, owner and diagnostics. The plan preview must explain the chain to a refusal, show permission changes and propose compatible sets. If there is no point, the agent proposes to the owner a narrow contract with a check. The sign of success is that an independent agent with only public materials builds Team Rules, finds an incompatibility and fixes it without access to the neighbours' sources. The catalogue gives no access to live application objects.

**Acceptance.** Repeat the chain on two hosts, including with three independent publishers. Add an unrelated plugin and a second workspace. At the scale from the [plan](QASPA_TS_WALLET_PLUGIN_EF_MIGRATION_PLAN_2026-12-20.md#5-how-to-prove-scale) measure the cost of building the plan, activation and update with a deep chain and with a hundred dependent plugins of one point. Check the number of modules actually recreated, leftover subscriptions and the absence of changes outside the chosen scope. For the current delivery, walk the route on the existing TEST host of Review. A second host is needed [for a claim of portability and scale](QASPA_TS_WALLET_PLUGIN_DELIVERY_2026-12-20.md#2-from-an-independent-author-to-personal-verification). Introduction into a real product is not part of this task. Check the execution profile and the constraints for the first scenario against the [new plan](QASPA_TS_WALLET_PLUGIN_PLATFORM_PLAN_2026-12-20.md). Until a verified isolation method appears, reject unsuitable code before import.

## Reproduction

From the Qaspa root in a separate temporary directory. Verified with Node 26.12.1 and the versions below.

```sh
work=$(mktemp -d) || exit 1
cp docs/product/research/fixtures/ts_wallet_plugin_chain.mts "$work/" || exit 1
cd "$work" || exit 1
npm install --save-exact --ignore-scripts --no-audit --no-fund \
  @extension-foundation/artifact-planner@0.1.0 typescript@7.0.2 @types/node@26.6.12 || exit 1
./node_modules/.bin/tsc --ignoreConfig --noEmit --strict --skipLibCheck false \
  --target es2024 --lib es2024,dom,esnext.disposable --types node \
  --module nodenext --verbatimModuleSyntax ts_wallet_plugin_chain.mts || exit 1
node ts_wallet_plugin_chain.mts
```
