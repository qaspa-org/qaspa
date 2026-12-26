# Plugins, slots and SPI: handover to another agent (20 Dec 2026)

> **Historical draft.** For implementation use the [current tasks and work boundaries](QASPA_TS_WALLET_PLUGIN_IMPLEMENTATION_2026-12-20.md). The text below preserves the earlier state of the discussion.

> Continuation from 20 December. The [critical review and reproducible checks](QASPA_TS_WALLET_PLUGIN_SPI_REVIEW_2026-12-20.md) examine one path for authors, automatic placement and live replacement of two providers at one point. Section 4 takes into account the later decision about LMU in production. The original draft is preserved below.
>
> The owner's new direction and the implementation boundaries are described in the [platform plan](QASPA_TS_WALLET_PLUGIN_PLATFORM_PLAN_2026-12-20.md). See also the [guide for a module and plugin author](QASPA_TS_WALLET_PLUGIN_AUTHOR_GUIDE_2026-12-20.md).

Status: research and draft proposals, not accepted decisions. What exactly was decided by the owner and what was proposed by the agent is separated in section 2. Any new package, D-item or CI gate requires a separate owner decision (see the repository's AGENTS.md).

This file is written so that the next agent can continue without reading the whole dialogue. Detailed reports lie alongside (section 11).

---

## 1. Goal and context

The owner is building an ecosystem of TypeScript projects (Agent Teams and Qaspa) and wants a **universal system of plugins, UI slots and extension points**, not a solution for one wallet. Many projects will use plugins, slots and extension points, and there will be a great many modules. So decisions that are hard to change later must be made at once, and everything else deferred without rework.

The first consumer: the new Qaspa wallet (TypeScript: web, React Native/Expo mobile, Electron desktop). But the design must not depend on the wallet.

The owner's requirements (verbatim in meaning):
- Universally: one library, with one owner, one contract; in projects only ports and the list of their own slots (the Library-first rule from the org Engineering Quality Standard).
- SOLID, Clean Architecture, DDD, DRY. No overengineering, but considering that large projects will be built on this. If the complex option is more correct, it may be taken.
- Fewer tests, only for what is most important and risky.
- Convenient Developer Experience with hundreds of modules, plugins and slots.
- A dev inspector is needed, it must be agent-oriented, but **not now**.
- Live module updates (Live Module Updates, LMU) apply only to UI plugins. Signing and keys only in the Rust core. Invariant screens (send confirmation, backup, mnemonic) are not replaced by plugins.
- Live updates on mobile are turned off by a flag by default (store policies), the architecture stays ready for them. We are not building an RN adapter for LMU now.
- Research results must be written down so that other agents see them.

## 2. What is decided and what is not

### Decided by the owner
1. **Id separator: `/`** (the question of `/` vs `#` is closed).
2. The SPI is universal, not tied to the wallet (many projects use it).
3. Build in at once what is hard to change later; defer the rest.
4. Invariant screens are not extension points.
5. Live updates only for UI plugins, on mobile off by default.
6. Dev inspector later, agent-oriented.
7. We do not take Tauri (the owner's decision on desktop, affects host ports).

### Proposed by agents, the owner did not confirm (consider a draft)
- The order model (section 5).
- The id rule `<moduleId>/<local>` and the check in the Get Modular plan compiler (section 6).
- ContributionGuard and the failure policy (section 7).
- Locating `placement` in the envelope (`schemaVersion` 3) instead of the payload.
- Whether a user layout (`layout`) is needed in the MVP.

### Correction to an earlier answer
Earlier I recommended `quarantine-members` for `after/before` cycles (excluding the participants of the cycle). This is wrong: an order hint must not remove a contribution from the UI. Correct: on a cycle drop edges, not vertices, and fall back to the canonical order with diagnostics. This correction is included in section 5.

## 3. What is already in the code (verified)

Source: the Extension Foundation repository (`agent-teams-ai/extension-foundation`), `packages/core/src/features/contributions/`, plus Get Modular (`agent-teams-ai/get-modular`).

- `OwnerExtensionPoint<Payload> = { id, revision, contracts: [{ operation: "replace"|"add"|"observe"|"decorate", id, revision, validate(value): value is Payload }] }`.
- `matchPointContributions(carrier, [points])` checks only the compatibility of the contribution package with the owner's points. Docstring: compatibility does not execute operations, does not choose providers, does not order wrappers, does not grant authority and does not own lifetime. **Order is not solved in the core, and that is right.**
- Contribution envelope: the keys are strictly fixed `contract, extensionPoint, id, operation, payload, required, schemaVersion` (`schemaVersion === 2`). There is no field for order.
- A point can have several revisions of one id at the same time. A duplicate (id, revision) gives `invalid-owner-points`, a duplicate contribution id in a batch gives `duplicate-contribution-identity`. An unknown point or revision for `required: false` gives omit with a reason.
- Identifiers: the regex `^[a-z][a-z0-9]*(?:[._/-][a-z0-9]+)*$`, the owner id must contain at least one separator. Limits: 64 points, 64 bindings. Validators are pure, without side effects.
- The study `docs/research/plugin-author-contracts-and-independent-development.md` (EF) has already accepted: order, cardinality and conflicts belong to the point (probe 17); Replace selects one permitted provider, and protected invariants and authorisation are outside replaceable points (probe 20); Observe cannot change or delay the result (probe 18); Decorate uses an explicit suffix of the same generation (probe 19); a universal order between unrelated points is not derived.
- EF status per README: the production Host, a stable public SPI and long-term installation are still open (OD-003). Two schemas prove extensibility, but not two independently written SPI implementations.
- Get Modular: `defineModule({ moduleId: "example/app", implementationId, owner: { authority, path }, provides, slots })`. The plan is deterministic and has a digest. A repeated binding gives `binding.duplicate-record`, not "last one wins". Diagnostics of missing/ambiguous/cyclic slot failures are part of probe 14 and GM #289 (in draft at the time of the study).
- Live Module Updates (`live-module-updates` on npm 0.5.0): the core does not use AsyncLocalStorage/async_hooks, the browser adapter (IndexedDB plus Web Lock) is about 324 lines. An RN adapter (SQLite/MMKV) is estimated at 300-600 lines plus 600-1500 of tests, not checked on Hermes and devices.

## 4. Proposed shape (syntax, draft)

The low level (`OwnerExtensionPoint`, the `schemaVersion` carrier) remains the only mechanism. On top a thin convenience layer is needed, not a second mechanism. This is my proposal:

```ts
// 1. The point owner defines it once (the owner's library)
export const homeWidget = definePoint({
  id: "wallet/home/widget", revision: 1,
  ordering: "grouped", groups: ["summary", "actions", "extras"], defaultGroup: "extras",
  cardinality: { max: 12 },
  trust: "ordinary",          // "invariant" = cannot be replaced
  contracts: [{ operation: "add", id: "wallet/home/widget", revision: 1, validate: isWidgetProps }],
} as const);                   // returns a typed ref PointRef<Id, Rev, Payload>

// 2. The host inserts a slot
<Slot point={homeWidget} props={{ account }} fallback={<Empty />} />

// 3. The plugin declares a contribution. Metadata is separate from executable code
export default definePlugin({
  id: "acme/price-card",                                  // = the author's module id
  contributions: [contribute(homeWidget, {
    id: "acme/price-card/widget",                         // <moduleId>/<local>
    placement: { group: "summary" },
    render: () => import("./PriceCard"),                  // lazy loading
  })],
});
```

Rules:
- `definePoint` builds an `OwnerExtensionPoint`, `contribute` builds a carrier. Compatibility is still checked by `matchPointContributions`.
- The payload type is inferred from `validate` (type predicate), it is not declared a second time.
- Metadata (what is declared) and the executable (render) are separated, as EF requires.
- Admission and permissions are decided by the host, not the plugin.
- TS types are for ergonomics, not for security. At the boundary the runtime checks everything anyway.

## 5. Order of contributions (the most important, irreversible)

### 5.1 What the industry says (checked against primary sources, links in the reports of section 11)
- **Who decides the order:** where there are many independent unfamiliar authors (Shopify, Medusa), the final word belongs to the user or merchant, and the author is given a `default_placement` and a limit (Shopify: three extensions per block). Medusa removed `.before/.after` in v2.17.2 and moved to Layout Configurations. Where authors are known and there is review (IntelliJ, Drupal, Eclipse, systemd), the author states the order relative to another's id. Even IntelliJ writes that `first/last` are not guaranteed.
- Numbers: Atlassian `weight` (ascending, default 1000, step 10), Jenkins `ordinal` (descending). The opposite signs show that numbers are not self-documenting.
- Order by installation or mounting time (WordPress, tapable, Vue Teleport) is unstable. For SSR it is a source of mismatches.
- Vue/Svelte/Astro/Qwik/Web Components slots solve a different problem: one consumer puts in one template, there are never many contributors. We take from there only the typing of slot parameters and fallback.

### 5.2 Conclusion of the critic agent (my assessment agrees), recommended minimal model
Principle: order is the point's policy. An order hint from the author never affects the presence of a contribution. The result is always complete and deterministic.

1. The point declares an order mode (the revision fixes it): `set` (order is not guaranteed by the contract, the consumer receives a canonically sorted list), `grouped` (the owner publishes ordered groups, a contribution chooses a group), `chain` (only semantic Decorate chains: outer/default/inner phases, without references to others).
2. There is one documented canonical order: (group index, then contribution id by code point). Not the order of installation, loading or mounting, not locale.
3. In the envelope one optional strict object `placement` (`schemaVersion` 3). For now only `placement.group` is allowed. The keys `after`, `before`, `weight` and `order` are reserved: the validator answers "reserved" instead of silently ignoring them (otherwise authors will start writing them "just in case" and we get behavioural debt).
4. The user's or owner's layout is host data, not contribution data: `layout: { pointId, revision, order: contributionId[], hidden: contributionId[] }`, applied on top of the canonical order. New contributions go to the end of their group, vanished ids remain as "tombstones". This is what makes the order stable for the end user, so layout is not a decorative upper layer.
5. Diagnostics instead of refusal: an unknown group for optional goes to `defaultGroup` with a diagnostic, for required the batch is refused.
6. Later and additively: `after/before` only to anchors published by the point owner, and to contributions of one's own namespace. Cycles are resolved by dropping edges. Do not introduce numeric weights.

### 5.3 Why not "phases + after/before + toposort" from day one (criticism of the previous recommendation)
Failure modes: a cycle arises only when plugins of different vendors are installed together, an author's test will not catch it; tie-break by id shifts neighbours when an unrelated plugin is installed; a fight for first place (phases only make it fiercer); `after` on another's id makes that id a public contract and breaks independent development; ordering must not be mixed with dependency (systemd separates them); a phase dictionary is a public contract and in effect numeric weights with five values; UI order (presentation) and the order of Decorate/Replace (semantics, security) are different problems.

### 5.4 Reversible and irreversible
Irreversible (expensive to change after third-party plugins appear): order belongs to the point, not the plugin; the canonical tie-break; stability and format of contribution ids (layout and telemetry rest on them); the principle "a hint does not affect presence"; group names in published points; separating `chain` from UI slots. Reversible: `after/before` to anchors, weights, cycle policy, layout editing UI, `explain()`, per-plugin limits. Keys can be added to the envelope but not removed, so "less now" is safer.

Size estimate: modes, groups, canonical sorting and `placement` validation 150-250 lines; applying layout 100-150; tests 150-200 (shuffle invariant, unknown group, reserved key, layout merge). Total 400-600 lines. `after/before` later is plus ~150.

## 6. Registry and ids (typing)

Recommendation (the agent's option, not confirmed by the owner):
- Object refs by value: `definePoint` returns an immutable ref with a phantom payload type, `contribute(ref, ...)` checks the payload against the ref. Backstage takes the same approach (`createExtensionPoint`, data refs).
- Id rule: `<moduleId>/<local>`, where the prefix must match the id of the declaring Get Modular module. Checked by the GM plan compiler (it knows which module declared what), diagnostic `id.namespace-violation`. The EF runtime checks (`duplicate-contribution-identity`, `invalid-owner-points`) remain a safety net.
- **Open nuance:** with `/` as the separator, the identifiers `acme/app` and `acme/app/plugin` make the owner ambiguous. A check "no moduleId is a strict segment prefix of another" is needed. The owner chose `/`, so the solution is exactly this: a check in plan compile. Verify against `owner.authority` and Get Modular diagnostics (#289) before adopting the rule.
- Revisions are integers. An additive payload change (optional fields) does not change the revision. An incompatible one is a new revision, the owner keeps the old ones for N releases. The matcher picks the revision itself, and when there is no compatible one for `required: false` it gives omit with a reason.
- Rejected: module augmentation in TS (no runtime, no duplicate check by value, depends on imports, breaks with two copies of a package, one global interface slows tsserver). Defer codegen from manifests until non-TS authors appear. Use branded strings only inside a ref.
- Risks: the owner prefix breaks ids in current fixtures (breaking is acceptable in the MVP, a migration note is needed); complex conditional types slow TS, keep them simple and measure on a synthetic of about 1000 points.
- Size: `definePoint/contribute` and types 120-160; prefix check in GM compile 80-120; type tests 100-150. Total 300-430.

## 7. Fault isolation (guard)

The honest boundary: in one JS realm an error boundary protects against errors, not against an attacker. A plugin in the same realm can overwrite prototypes, hang a loop, steal tokens. Real isolation is another process, worker or iframe. For first-party a guard is enough, for third-party a separate tier is needed (iframe/worker) and that is a separate project, not to be built in the MVP.

- **Point trust tiers:** `invariant` (transaction confirmation, keys, authentication are not points at all, only decorative `observe/add` in isolated slots are allowed), `first-party` (boundary plus quarantine), `third-party` (future).
- **Failure policy by operation**, like Kubernetes `failurePolicy`: `add` a stub and the rest live on; `observe` errors are swallowed with telemetry and never affect the foreground; `decorate` the owner decides (`skip` or `fail`, for security wrappers fail-closed); `replace` rollback to the owner's default.
- **Mechanics:** `ContributionBoundary` (ErrorBoundary plus Suspense plus lazy), `guard(fn)` for event handlers and async (a React boundary does not catch them), `withTimeout` with `AbortSignal` (does not interrupt a synchronous infinite loop), circuit breaker (3 failures in 60 s, quarantine until the generation changes), a single telemetry format without payload and PII, a diagnostics panel "ok/omitted/quarantined and reason".
- **Failure modes:** an infinite synchronous loop and leaks cannot be cured without a worker; silent quarantine hides regressions (a metric of the quarantined share is needed); the fallback itself must not be plugin code.
- Size: `ContributionBoundary` 70-100; guard/timeout/quarantine in the headless core 150-200; telemetry 40-60; policy 40; tests ~250. Total 550-650.

## 8. Layers and placement

My proposal, consistent with the overall architecture (cross-platform section):
```
contracts (point types, carriers)  ->  core (pure TS: match, order, guard without React)
  -> headless (controllers, host-kit: admission, permissions, lifecycle, LMU generations)
  -> bindings-react (<Slot>, <ContributionBoundary>, hooks)
  -> ui-kit, features (product), apps
```
- One shared `plugin-host-kit` library (the host core). Each project provides only ports (storage, authorisation source, resources) and its own slots.
- The core and contracts do not depend on React (dependency inversion).
- Direction boundaries are checked by FMS (Foundation-First).
- Placement: Foundation libraries in the ui-foundation / extension-foundation org, product features in product repositories. The owner decides the final placement.

## 9. What still has to be researched or decided before writing plugins

SPIKE before development: slot contract versioning (how many revisions we keep, Grafana broke the API many times, at Shopify a version lives at least 12 months); lifecycle and cleanup (IntelliJ requires `dynamic`, Obsidian resources must be released by hand); state ownership on remount; performance budget (Shopify: bundle no more than 64 KB, Grafana `limitPerPlugin`); hot update (atomic plan replacement plus keyed reconciliation, GM's deterministic plan with digest simplifies this); SSR (only if needed); styles (there is a report on styles).
DEC without a prototype: dependencies between plugins (separately from order, `requires/optional`); i18n; a11y (DOM order equals visual order, layout does not break tab order); plugin-to-plugin communication (only through the owner's contracts or events); id conflict policy; slot cardinality (in the point declaration).
LATER with a reserve in the contract: capabilities and telemetry.

## 10. DX of the layer on top of the core (what to build first)

In descending order of value (the agent's estimates, not tested in practice):
1. Typed `definePoint` and `contribute` (150-300 lines).
2. Manifest lint in CI: id uniqueness, point existence, revision compatibility, owner prefix (200-400).
3. `explain()`: "point, contributions, who was rejected and why" (100-250). UI overlay later, the inspector for agents later by the owner's decision.
4. Contract test kit at 10-20 contributions (150-300).
Avoid: numeric priorities as the main mechanism; id code generation before typed refs; a permissions model before third-party plugins; a parallel old and new API.

## 11. Where the details are

In this same directory `docs/product/research/` (PR qaspa-org/qaspa #133):
- `QASPA_TS_WALLET_PLUGIN_SLOT_ORDER_REGISTRY_ISOLATION_2026-12-19.md` (order, registry, isolation, links to sources).
- `QASPA_TS_WALLET_SLOT_DX_INDUSTRY_2026-12-19.md` (VS Code, Backstage, Grafana, Medusa).
- `QASPA_TS_WALLET_SLOTS_FRAMEWORKS_ORDERING_CRITIQUE_2026-12-20.md` (slots in Vue/Svelte/Angular/IntelliJ/Drupal/Shopify and criticism of the order model, 17 missed questions).
- The overall picture of platforms: `QASPA_TS_WALLET_DIRECTION_2026-12-19.md`, `..._CROSS_PLATFORM_SHARING_...`, `..._STYLING_STACK_...`, `..._WALLET_NATIVE_PORTS_...`, `..._T3_CODE_ARCHITECTURE_...`.
- Spike results and additional reports of 20 Dec: NitroUI, criticism of T3 and Electron and RN-web, the signing bridge on mobile, WASM, FFI and shell spikes (Expo plus RN-web plus Electron).

Labels in the studies: `[V]` checked against a primary source (quotes went through the fetch tool's retelling, verbatim accuracy is not guaranteed), `[K]` from general knowledge and not re-checked, `[M]` the agent's opinion. Not confirmed: IntelliJ behaviour on cycles and unknown ids, Drupal `#weight`, Eclipse e4, the order of Angular multi-providers, Salesforce, Solid, Joomla, Rails, Strapi/Payload, Kubernetes-like registries, react-slot-fill and Module Federation.

## 12. What the next agent should do

1. Do not start with building: first check 3 open nuances: (a) whether the mode model `set|grouped|chain` is needed or one mode is enough for the MVP; (b) the place of `placement` (envelope `schemaVersion` 3 or payload); (c) the id rule `<moduleId>/<local>` against `owner.authority` and Get Modular diagnostics (#289). Prepare short options with an estimate and recommendation for the owner.
2. Write an implementation plan with scope boundaries: what is in the first release, what is reserved in the contract, what is deferred. Show it to an independent critic (agents `critic`/`reviewer`, Opus, effort medium) before implementation.
3. Prototype 1-2 spikes from section 9 (hot update plus lifecycle, contract versioning), on one real consumer (a wallet screen) plus on a synthetic of about 200 contributions to assess performance.
4. Implementation by layers: contracts, core (match, order, guard), bindings-react, lint/explain. Tests only for what matters most: shuffle invariance of order, cycles and dropped edges, reserved keys, guard quarantine and timeout, layout merge.
5. Do not touch Tauri (excluded), do not build the LMU RN adapter, do not add a permissions model and dev inspector before the owner's decision.

## 12a. What we are not sure of (an honest list)

1. **Whether a mode model of order is needed.** The critic recommends `set | grouped | chain`, but this is my agreement with their conclusion, not checked on a prototype. Perhaps one `grouped` mode is enough for the MVP.
2. **Where `placement` lives:** in the envelope (`schemaVersion` 3) or in the payload under the owner's schema. The envelope gives one implementation for all points, but breaks the format (breaking is acceptable in the MVP). There is no owner decision.
3. **Id rule vs Get Modular.** Not verified against `owner.authority`, `path` and GM diagnostics #289 (draft at the time of the study). Perhaps GM already sets segment rules and our rule duplicates them.
4. **Whether a user layout is needed in the MVP.** The critic believes it makes the order stable and is not optional. The owner did not discuss it.
5. **Whether a separate package for guard is needed** or it goes into host-kit.
6. **Cost.** The line estimates (in total about 1400-1700 for order, registry and guard) come from analysis, not measured. The real size may differ twofold.
7. **Performance with hundreds of contributions, hot update without state loss, SSR.** Nobody measured.
8. **Compatibility with LMU.** LMU was checked on the Node side and in the browser adapter. Slot behaviour on atomic plan replacement on mobile and in Electron was not checked.
9. **Unconfirmed sources.** The list in section 11 (IntelliJ cycles and unknown ids, Drupal `#weight`, Eclipse e4, Angular multi-providers, Salesforce, Solid, Joomla, Rails, Strapi/Payload, Kubernetes-like registries, react-slot-fill, Module Federation). Quotes went through the fetch tool's retelling.
10. **EF status:** the production Host and a stable SPI remain open (OD-003). It is not known how the EF owners will assess the `definePoint/contribute` layer. It must be agreed with the EF owners before implementation, not after.

## 12b. Reading order for a new agent

1. This file in full.
2. `QASPA_TS_WALLET_SLOTS_FRAMEWORKS_ORDERING_CRITIQUE_2026-12-20.md` (criticism of order, 17 missed questions, minimal model).
3. `QASPA_TS_WALLET_PLUGIN_SLOT_ORDER_REGISTRY_ISOLATION_2026-12-19.md` (details on the registry, isolation, links to sources; its order recommendation is partly superseded by the criticism above).
4. `QASPA_TS_WALLET_SLOT_DX_INDUSTRY_2026-12-19.md`.
5. Code: the repository `agent-teams-ai/extension-foundation` (`packages/core/src/features/contributions/`, `docs/research/plugin-author-contracts-and-independent-development.md`), `agent-teams-ai/get-modular` (`packages/core` README), `agent-teams-ai/live-module-updates`.
6. Direction context: `QASPA_TS_WALLET_DIRECTION_2026-12-19.md`.

## 12c. Candidate wallet slots (first consumer, an example, not a decision)

To check SPI universality on a real case, without tying the core to the wallet: `wallet/home/widget` (add, grouped), `wallet/settings/section` (add, grouped), `wallet/send/review-hint` (observe, decorative; the confirmation screen itself is not a point), `wallet/activity/row-badge` (decorate, chain, fail-closed not needed), `wallet/theme/tokens` (replace with one provider, rollback to default). Not slots and not points: send confirmation, backup and mnemonic, the password entry screen, any work with keys (Rust core only).

## 12d. Main risks (for prioritisation)

1. Choosing the envelope and id format wrongly: after third-party plugins appear it cannot be changed without breakage (irreversible, see 5.4).
2. Building a big model (phases, weights, chain) before the need and getting behavioural debt. Principle: reserve keys, but do not implement them.
3. Untrusted plugins in one realm: an error boundary is not protection against an attacker. While plugins are only first-party, fine, otherwise iframe/worker is needed.
4. Divergence from the EF and GM owners: the `definePoint/contribute` layer and the id rule must be agreed with them.
5. Live updates on mobile are off, but slots and ports must be ready for atomic plan replacement. Not checked.

## 13. Limitations and working rules (from the owner's instructions)

Answers and documents for the owner in Russian; GitHub texts in an ordinary human style, without long dashes; commits from the current git user (local config), without mentions of AI; new PRs draft only; merge only with the owner's explicit approval; do not call destructive git commands; latest stable versions without alpha/beta/RC; ORM instead of raw SQL; use light models for mechanical work (Haiku/Sonnet), Opus medium for implementation and review, Opus high only for critical; do not tag or mention the original Kaspa project in Qaspa issues/PRs.
