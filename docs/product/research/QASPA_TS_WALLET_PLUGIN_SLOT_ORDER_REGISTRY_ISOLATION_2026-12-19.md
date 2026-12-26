# Plugins and slots: ordering, typed registry, failure isolation (2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. Items labelled as general knowledge were not re-checked in this session.

Labels: [V] - verified against the primary source (link, verbatim quote in the text); [K] - from general knowledge, NOT re-checked in this session (Eclipse/OSGi, Drupal, Gatsby/Strapi/Payload, Android, browser extensions, Koa/Redux); [M] - my opinion/proposal.

## 0. What we already have (verified in the code)

Source: clone of extension-foundation, `packages/core/src/features/contributions/`.
- `matchPointContributions(input, points)` checks only the compatibility of a contributions package with the owner's points. Docstring: "Compatibility neither executes the four operations nor selects providers, orders wrappers, creates subscriptions, grants authority or owns runtime lifetime." [V] So ordering is not decided in the core at all, and that is correct: the place to decide it is above the matcher.
- The contribution envelope is strictly fixed: keys `contract,extensionPoint,id,operation,payload,required,schemaVersion` (schemaVersion === 2). There is no field for ordering. [V]
- An owner's point can have several revisions of one id at the same time (`Map<id, Map<revision, point>>`); a duplicate (id, revision) -> `invalid-owner-points`; a duplicate contribution id in a batch -> `duplicate-contribution-identity`. Contracts inside a point: key `operation:id:revision`. [V]
- Id: `^[a-z][a-z0-9]*(?:[._/-][a-z0-9]+)*$`; an owner's id (point, contract) must contain at least one separator (`ownerIdentity`, `+` instead of `*`). Length limit `contributionLimits.identityUnits`. [V]
- In docs/research/plugin-author-contracts-and-independent-development.md (probe table): "17 | Retain: Add cardinality, order and conflict are point-owned"; "20 | Replace selects one permitted provider ... protected invariants and authorization are outside replaceable points"; "18 | Probe: Observe must not alter or hold the foreground result"; "19 | Decorate uses an explicit same-generation suffix"; "No universal ordering across unrelated points is inferred." [V] That is, the principle "ordering belongs to the point owner" is already accepted. My recommendations do not violate it; they refine its form.
- Get Modular (repo agent-teams-ai/get-modular, packages/core README): `defineModule({ moduleId: "example/app", implementationId: "example/app/default", owner: { authority: "example", path: ["app"] }, provides, slots })`, `required/optional/many`, deterministic plan + digest, "Repeated binding records for one consumer/slot are rejected with `binding.duplicate-record`; they are not merged or resolved by first/last wins." A module id is a slash path, with an explicit `owner.authority`. [V] The diagnostics "missing/ambiguous/cyclic slot failures" are probe 14 in the extension-foundation plan, GM #289. [V]

Conclusion: we already have (1) a deterministic plan compiler with a digest, (2) a slash namespace for modules, (3) the principle "ordering belongs to the point". What is missing: the data shape of ordering, the algorithm, id rules for points/contributions, the failure policy.

---

## A. ORDERING between contributions

### A.1 What the industry does (facts)

| System | Mechanism | Source / quote |
|---|---|---|
| Rollup | Order = the order of the user's plugins array; a hook has `order: "pre"/"post"`. | rollupjs.org/plugin-development: "all of them will be run in the specified plugin order"; `order`: "either run this plugin first ("pre"), last ("post"), or in the user-specified position"; "If several plugins use "pre" or "post", Rollup runs them in the user-specified order." [V] |
| Vite | Fixed buckets (phases): alias, user `enforce:'pre'`, core, user without enforce, build, user `enforce:'post'`, post-build. Inside a bucket - array order. | vite.dev/guide/api-plugin: "A Vite plugin can additionally specify an `enforce` property ... to adjust its application order." [V] |
| tapable (webpack) | `stage` (number, default 0) + `before` (tap name). | github.com/webpack/tapable: "Taps with a lower stage run before taps with a higher stage. Taps with the same stage run in registration order."; "The tap is inserted before the named tap(s). Unknown names are ignored." [V] (the fetch tool's retelling of the README; I do not guarantee it is verbatim) |
| Babel | Positional: "Plugins run before Presets. Plugin ordering is first to last. Preset ordering is reversed (last to first)." | babeljs.io/docs/plugins [V] |
| VS Code menus | `group@order`; `navigation` is always first; groups are sorted lexicographically; inside a group: "The order inside a group depends on the title or an order-attribute"; visibility is `when`. | code.visualstudio.com/api/references/contribution-points [V] |
| WordPress | Numeric priority, default 10, "Lower numbers correspond with earlier execution"; on a tie - order of addition. | developer.wordpress.org/reference/functions/add_action/ [V] |
| systemd | `Before=/After=` are edge constraints, separate from dependencies: "requirement dependencies do not influence the order in which services are started or stopped"; without an ordering edge: "no ordering takes place". I found nothing about cycle resolution in the loaded piece of the page. | freedesktop.org systemd.unit [V]; cycle handling (systemd deletes jobs, logs "Found ordering cycle") [K] |
| Kubernetes admission | Webhook order is not fixed by the contract; "A single ordering of mutating admissions plugins (including webhooks) does not work for all cases"; `reinvocationPolicy` default Never, "Webhooks that use this option may be reordered to minimize the number of additional invocations."; mutating run before validating (two phases). | kubernetes.io/docs/reference/access-authn-authz/extensible-admission-controllers/ [V] |
| Backstage frontend | Order of attached extensions = order in the config/of enabling; the advice is to keep order-sensitive extensions disabled by default. A tree with one `attachTo` per extension => no cycles in the tree. | backstage.io/docs/frontend-system/architecture/extensions: "pushing it to the end of the list"; "the order in which their are enabled in the configuration" [V, tool's retelling] |
| Medusa v2 widgets | Zone (`zone`), order between widgets is not specified: "Widgets are now placed at the end of the zone"; `.before/.after` "have no effect ... in Medusa v2.17.2 and later" (except login); the user moves widgets via Layout Configurations. | docs.medusajs.com/learn/fundamentals/admin/widgets [V] |
| Eclipse/OSGi start levels, Drupal weights, Gatsby/Strapi/Payload, Koa/Redux middleware, Android init | OSGi: numeric start levels; Drupal: numeric `weight` + alphabet on a tie; Koa/Redux: array order; Android init: `class`/`on` triggers. | [K], not checked |

Observations (my conclusions from the facts):
1. All mature systems combine no more than 2 axes: a coarse phase (enforce/stage/two-phase K8s/navigation group) + fine tuning (position/before/@order). A pure global numeric priority remains only in the WordPress/Drupal style and is known for the "everyone sets 1/-999" race.
2. Registration/installation order ("same priority -> as added") is the most frequent cause of instability: the order depends on load order (WordPress, tapable). In our plans plugins come from composition, and "same plugins -> same order" is an explicit requirement, so the tie-break must be by a canonical key only, not by arrival order.
3. `before` on a nonexistent id is silently ignored in tapable [V]. For hundreds of plugins this is a quiet loss of intent; a diagnostic is needed.
4. Kubernetes itself admits that a single order does not suit everyone, and arrived at phases + reinvocation. Medusa dropped `.before/.after` and moved to a user layout - a signal that author-declared relative ordering between other people's widgets scales poorly as a public contract.

### A.2 Recommendation [M]: "owner phases + optional constraints within a phase + deterministic tie-break + a user layout layer at the owner"

Principle: ordering is point policy (point-owned); a plugin only expresses intent within the vocabulary the owner issued.

**Data shape**

Declaration at the owner (in `OwnerExtensionPoint`, extension v3, or a neighboring `PointOrderPolicy` bound to point id+revision):
```ts
interface OrderPolicy {
  phases: readonly string[];          // ordered vocabulary: ["first","early","default","late","last"]
  defaultPhase: string;               // required, must be in phases
  constraints: "none" | "within-phase"; // whether after/before are allowed (default within-phase)
  onCycle: "refuse-batch" | "quarantine-members";
  onUnknownTarget: "ignore-with-diagnostic" | "refuse";
  layout?: boolean;                   // whether the owner reads the user layout
}
```
Intent at the plugin (in the contribution envelope, optional field `placement`; or in the payload under the owner's schema, see below):
```ts
interface Placement { phase?: string; after?: readonly string[]; before?: readonly string[] } // ids contribution
```
There are no numeric priorities in the public API. The properties of `first/last` absolutes are expressed by phases (`first` can be occupied only by what the owner permitted: `phases` by default has no `first/last` for third parties, they are reserved for the owner - "what to show authors: only phases and after/before; everything else (onCycle, layout, reserved phases) only to the owner/host").

**Algorithm** (a pure function `orderContributions(policy, matched, layout?) -> {ok, order, diagnostics}`, outside `matchPointContributions`):
1. Validate the phase of each contribution against `policy.phases`; unknown -> diagnostic `order.unknown-phase` (refuse for required, omit for optional, as already done for an unknown point).
2. Apply `layout` (user overrides of phase/position by contribution id) - only if `policy.layout`; a data layer, not code.
3. For each phase (in vocabulary order): build a graph from `after/before` only between the participants of this phase. A reference to a participant of another phase -> `order.cross-phase-constraint` (contradictory or meaningless, because phases are already ordered; report it, do not stay silent). A reference to a missing id: per `onUnknownTarget` (ignore by default, but with an info-level diagnostic: an optional plugin may not be installed - that is normal).
4. Topological sort with Kahn's algorithm and a deterministic choice of the next node: minimum by the canonical key `contribution.id` (code units, not locale!). The result thus depends only on the set of contributions and their constraints, not on load order.
5. Cycles: detect the remainder after Kahn, find the SCCs (Tarjan) and return the path `a -> b -> c -> a`. Policy: `refuse-batch` (for critical points - as `required`) or `quarantine-members` (exclude the SCC members from the phase, arrange the rest, diagnostic `order.cycle` with names). 
6. The result is included in the GM plan (compilation is already deterministic and has a digest) => order can be compared between installations by digest. If the set of plugins changes, the digest changes; this is expected.

**Stability**: the invariant "same set + same constraints + same layout => same order" is checked by a property test on random permutations of the input (shuffle(input) gives identical output). Adding a new plugin without constraints inserts it at a position by id within its phase - it may shift its alphabetical neighbors. This is a deliberate trade-off: treat the "default" order inside a phase as not significant; a significant order must be expressed by a constraint or a separate phase. Advise the owner of a point with a significant order: phases instead of long after chains.

**Failure modes / what is critical**
- Transitive "after" races: A after B, B after C, C after A from independent authors -> a cycle only on joint installation, no author's test will catch it. A diagnostic at the plan level (GM compile) is needed, not at runtime; and the `quarantine-members` policy by default for UI points (better to lose two widgets than the whole screen), `refuse-batch` for security/decorate points.
- Constraints as hidden coupling: `after: ["acme/billing/invoice-widget"]` ties a plugin to someone else's id. Solution: constraints are soft (no target - ignored) and create no installation dependency; a hard dependency is a separate slot/require in GM, not ordering (systemd separates them the same way: ordering is orthogonal to requirement [V]).
- Phase sprawl: if the owner adds 12 phases, the result is numeric priority under another name. I recommend 3-5 phases, review of the vocabulary as a public contract; changing the vocabulary = a new revision of the point.
- Decorate/wrapper chains: order determines semantics (outer/inner). For decorate, do not allow `constraints`, only the phases `outer/default/inner` and tie-break by id, otherwise someone else's plugin can slip under a security wrapper. This is consistent with their "explicit same-generation suffix" [V].
- Changing a contribution id = changing the order under tie-break: the id is part of the public contract, do not rename without a revision.
- The user layout is saved by id; when a plugin is removed, orphaned records must be shown/cleaned up, not applied silently.

**In LOC** [M, estimates]: `orderContributions` + types ~170-230 lines; diagnostics/Tarjan path ~60; extending the envelope/schemaVersion 3 and validating `placement` ~60-100; tests (shuffle property, cycle, cross-phase, unknown target) ~250. Total ~550-650 lines, moderate confidence in the estimate.

**Placement: envelope or payload?** [M] I recommend an envelope field `placement` (a common vocabulary, common diagnostics, a single implementation for all points - exactly the rule "one task - one implementation"). The payload variant would multiply implementations per point. The price: schemaVersion 3, but a breaking change on the MVP is allowed by your rules; a migration note is needed.

### A.3 Alternatives

**Alt. 1: numeric priority (WordPress/Drupal/tapable stage).** + simplest (~50 lines), familiar. - a race of numbers, cannot express "after a specific X", magic constants, collisions on a tie are resolved by load order (instability), a tie-break is needed anyway. Fits small, closed systems, not hundreds of independent authors.

**Alt. 2: global before/after without phases (systemd).** + expresses any relation, topological sort and cycles are well-understood theory. - at the scale of hundreds of plugins a cycle arises on joint installation; global analysis is needed; slowly converging behavior with unfortunate constraints; other people's ids in plugin metadata. Systemd works because unit files are under a single distribution review. Medusa dropped `.before/.after` [V].

**Alt. 3: only a user/owner layout (Backstage config order, Medusa Layout Configurations, VS Code group@order under the owner's control).** + no conflicts between authors, maximally honest. - no reasonable order "out of the box" without configuration; not reproducible without the config; not applicable to headless chains (decorate). A good top layer (we included it as `layout`), but not the only mechanism.

Outcome: chosen is a combination of phases (coarse, public) + within-phase constraints (fine, optional) + layout (owner/user) + tie-break by id. Everything else is not exposed to authors.

---

## B. TYPED registry and IDs

### B.1 Facts
- Module augmentation in TS: "You can't declare new top-level declarations in the augmentation — just patches to existing declarations."; "Default exports also cannot be augmented". The effect applies only if the file with `declare module` got into the program (in the example the consumer does `import "./map"`). typescriptlang.org/docs/handbook/declaration-merging.html [V]. My conclusions [M]: a global registry via augmentation gives quiet side effects on import, has no duplicate detection by value (conflicting interface properties with different types = TS error, but identical types merge silently), depends on package versions (two package instances - two different augmentation targets), and does not exist at runtime at all - neither can an id be checked nor a manifest built.
- Backstage backend: `createExtensionPoint<T>({ id: 'scaffolder.actions' })`, the point is exported from a node-library package and imported by reference; about the id format and uniqueness "The doc doesn't give rules"; breaking changes: create a new point with a different name (`...V2ExtensionPoint`). backstage.io/docs/backend-system/architecture/extension-points [V, retelling].
- Backstage frontend: an extension id is built from kind/namespace/name, "it should ideally be unique across the entire Backstage ecosystem"; duplicates give an error or an override; data ref = id + TS type, a repeated output with one ref is a conflict/error. [V]
- Our code: ids are already regularly validated at runtime (validId) and duplicates are caught at capture (see section 0). [V]
- Branded string types, JSON schema, codegen from a manifest: [K] as classes of solutions; I have not cited separate primary sources here.

### B.2 Recommendation [M]: "ref objects by value (const-asserted, imported by reference) + owner-prefix id as a checkable rule + duplicates are caught by the GM plan compiler, runtime is the safety net"

1. **A point definition** returns an immutable ref with a phantom payload type:
```ts
const slot = definePoint({            // @extension-foundation/core
  id: "acme/dashboard/widgets",       // owner-prefix, see below
  revision: 1,
  contracts: [{ operation: "add", id: "acme/dashboard/widget", revision: 1, validate: isWidget }],
} as const);                          // ref: PointRef<Id, Rev, Payload>
```
`Payload` is inferred from `validate` (type predicate), not declared a second time.
2. **A contribution** is created through the ref: `contribute(slot, { id: "acme/billing/invoice-widget", payload })`; TS checks the payload by the ref, and the id by the template type `` `${ModuleId}/${string}` ``, where `ModuleId` is the literal type of the author module's id (from `defineModule`). The id string in the wire format stays a plain string; the ref is needed only at authoring time.
3. **Wire/runtime does not trust types**: `matchPointContributions` still checks everything at runtime (already so). TS is ergonomics, not security.
4. **Namespace rule (single for GM and extension-foundation)** [M]:
   - Every id = `<moduleId>/<local>`, where `<moduleId>` is the id of the declaring module from Get Modular (its format is already a slash path, `example/app`). For a point: `<ownerModuleId>/<pointName>`; for a contribution: `<contributorModuleId>/<localName>`; a contract: `<ownerModuleId>/<contractName>`.
   - The check "prefix = id of the declaring module + `/`" is performed in the GM compile plan (it knows which module declared what) - diagnostic `id.namespace-violation`. Thus one owner per id; duplicates are impossible between modules (different prefixes) and localized within a module.
   - Coincidence with the existing `ownerIdentity` (a separator is mandatory) is natural; the separators `[._/-]` are allowed, but for the prefix rule use only `/` as the module boundary. This must be fixed: a module id cannot end in a match with another module id + `/` (otherwise `acme/app` and `acme/app/plugin` give an ambiguity of owner). I recommend the check "no moduleId is a strict segment-wise prefix of another", or (simpler) include an explicit boundary in the id: `<moduleId>#<local>`. `#` currently does not pass `validId` - a regexp extension would be required. To decide: [M] I would choose `#` (unambiguous parsing, after the model of a URL fragment), the price is extending the regexp and a migration.
   - This has not been checked: GM may already have segment/authority rules (`owner.authority` + `path`); before accepting, check against GM #289/diagnostics and the source of truth in the get-modular/docs repo. [Not fully verified]
5. **Versioning**: an integer `revision` (already exists), several revisions of a point at the same time at the owner (supported by the code [V]); rules: an additive payload change (optional fields) does not change the revision; an incompatible one - a new revision, the owner keeps the old one for N releases. Better than Backstage's `V2ExtensionPoint` naming (name in the name), because the matcher itself picks the revision and for `required:false` gives omit with the reason `unsupported-point-revision` [V].
6. **Duplicates**: (a) build time: GM compile is responsible for "one id - one owner" by the prefix rule and for duplicates in the `binding.duplicate-record` style; (b) lint/TS: catches nothing (a literal in two files is simply two constants), so do not regard TS as protection; (c) runtime: `duplicate-contribution-identity` and `invalid-owner-points` already exist [V]. Mandatory: a test on hundreds of modules that plan compilation gives the same list of duplicates.

### B.3 Rejected/alternatives
- **Alt. 1: module augmentation registry (`interface SlotRegistry { "acme/x": Payload }`).** + convenient string literals, autocomplete. - see B.1: no runtime, no duplicate check by value, depends on import, breaks with two copies of a package, one global interface for hundreds of modules slows tsserver [K]. Acceptable as a thin optional layer on top of refs, not as the source of truth.
- **Alt. 2: codegen from manifests (JSON schema/manifest -> .d.ts).** + a single source for TS, runtime and documentation, duplicates are caught at generation, suits third-party plugins without TS. - one more build step, stale artifacts, more infrastructure (~500-800 lines + CI). Good as a next step when non-TS authors appear; GM already produces a plan with a digest, generation from it can be added later without changing the shape of refs.
- Branded strings (`type PointId = string & {__b: "point"}`) - protect against mixing up point and contribution ids, cheap (~20 lines), but carry no payload type; used inside refs, not as a standalone solution.

**LOC** [M]: `definePoint/contribute` + types ~120-160; prefix check in GM compile ~80-120 + diagnostic; type tests (`tsd`/expectTypeOf) ~100-150. Total ~300-430.

Risks: (1) "owner-prefix" breaks ids already fixed in fixtures (a migration pass is needed, breaking is allowed on the MVP); (2) complex conditional types slow TS compilation with hundreds of points - keep types simple (literal + generic), measure on a synthetic set of 1000 points (the GM README already has the practice "1,000 literal declarations" [V]).

---

## C. FAILURE ISOLATION

### C.1 Facts
- React: error boundaries do not catch errors in "Event handlers", "Server side rendering", "Errors thrown in the error boundary itself", and "Asynchronous code (e.g. setTimeout or requestAnimationFrame callbacks)" (except `startTransition`). react.dev/reference/react/Component [V].
- Backstage frontend: `ExtensionBoundary` wraps an extension in Suspense + an error boundary with a fallback; "it would prevent the rest of the plugin to crash." [V, retelling]
- VS Code: a separate Extension Host; it prevents "Slowing down UI operations"; "misbehaving extensions should not impact the user experience"; there are a local and a remote host. code.visualstudio.com/api/advanced-topics/extension-host [V]. What the host does on a crash the page does not say [V: no information]; known behavior (the host restarts, a notification is shown in the UI, on repeats the extension may be disabled/"unresponsive" profiling) [K].
- Grafana: "By default, Grafana requires all plugins to be signed before it loads them."; in dev mode a signature is not required; Community/Commercial levels, private - only inside the organization. grafana.com/developers/plugin-tools/publish-a-plugin/sign-a-plugin [V]. Grafana runs frontend plugins in one JS realm with the application [K] - the signature is a trust mechanism, not isolation.
- Kubernetes: `failurePolicy` defaults to `Fail`, allows `Ignore`; "The timeout for an admission webhook defaults to 10 seconds" (range 1-30 s). [V] This is the canonical example of a per-extension failure policy and timeout at the point owner.
- Browser extensions (separate process/world, permissions in the manifest), Android (a process per application, permissions, ANR watchdog): [K], not confirmed in this session.

### C.2 Recommendation [M]: "a ContributionGuard at the host, policy by the point's trust tier, with no claim to security within one realm"

The key point of honesty: for plugins in one JS realm (our case - modules in one build) an error boundary is protection against **errors**, not against a **malicious actor**. A plugin in the same realm can rewrite prototypes, hang a loop in the event loop, steal tokens. Real isolation = another process/worker/iframe/sandbox (VS Code extension host, Grafana signed policy, browser extension worlds). While all plugins are first-party/signed/in one repo, a guard is enough; for third-party code a separate tier with iframe/worker is needed, and that is a separate project (do not build it now).

**Point trust tier** (the owner declares it in the policy):
- `invariant`: no replace/decorate for others; the host screen renders without slots, critical parts (transaction confirmation, keys, authentication) are not points at all. Consistent with their "protected invariants and authorization are outside replaceable points" [V]. Only `observe`/`add` in separate decorative slots with isolation are allowed.
- `first-party`: boundary + quarantine (below).
- `third-party` (future): a separate runtime (iframe/worker), communication by messages; not part of the MVP.

**Failure policy by operation** (in the point policy, like K8s failurePolicy [V]):
- `add` (UI slot): fallback = nothing/placeholder, the other contributions stay alive.
- `observe`: errors/timeouts are swallowed + telemetry, never affect the foreground (their probe 18 [V]).
- `decorate`: `onFailure: "skip" | "fail"`; by default `fail`-closed for security wrappers, `skip` for cosmetic ones; the owner decides.
- `replace`: on failure - fall back to the owner's default implementation; a replacement cannot be the only implementation of an invariant.

**Mechanics** (per contribution id):
1. UI: `<ContributionBoundary id>` = ErrorBoundary + Suspense + lazy loading; `resetKeys`/retry button; errors in event handlers and async must be caught explicitly (React does not catch them [V]) through `guard(fn)` wrappers and global `onerror`/`unhandledrejection` with attribution by contribution id (where possible).
2. Headless: `await withTimeout(guard(call), policy.timeoutMs)` + `AbortSignal` (cooperative; does not interrupt a synchronous infinite loop - honestly: this cannot be cured without a worker/process). Set the default timeout explicitly in the point policy (reference: K8s 10 s default [V], for UI slots far less - hundreds of ms for initialization [M]).
3. Quarantine (circuit breaker): a failure counter `N=3` over a window `W=60 s` -> state `quarantined` until a generation change/restart; in the UI - "widget disabled" + details in diagnostics. Do not silently persist quarantine between runs: either in an explicit user setting, or reset it (otherwise a failure makes a feature "disappear" forever without a trace). A half-open attempt on manual retry.
4. Telemetry: a single event contract `{contributionId, pointId, revision, operation, phase: load|render|call, kind: error|timeout|quarantine, count, generation}`; no payload and no PII.
5. Diagnostics are visible: a page/panel "contributions: ok/omitted/quarantined + reason" (one per host) - otherwise debugging is impossible with hundreds of plugins.

**Failure modes to be aware of**
- An infinite synchronous loop/memory leaks in one realm are caught neither by a boundary nor by a timeout. The only measures: a watchdog + a tier with worker/iframe, or accept it as a first-party risk.
- Cascading re-render: a faulty boundary with retry without backoff creates a loop; a limit by quarantine is needed.
- A quiet quarantine hides regressions: the "share quarantined" metric must be on the dashboard/in CI e2e.
- The fallback can itself fail (an error in a boundary is not caught [V]) - the fallback must be a host primitive without plugin code.
- A `required: true` contribution + failure at load: already decided at the match level (refuse the batch) [V]; at runtime a policy is needed (degrade the screen vs stop), set by the owner.

**LOC** [M]: `ContributionBoundary` (React) ~70-100; `guard/withTimeout/quarantine` (headless core, without React, in a separate package) ~150-200; telemetry types and sink interface ~40-60; policy types ~40; tests (failure, timeout, quarantine, reset) ~250. Total ~550-650.

### C.3 Alternatives
- **Error boundary only (Backstage approach):** ~100 lines; enough for first-party UI, does not cover headless/timeouts/repeats.
- **Process/worker isolation (VS Code host, browser extensions):** real protection against hangs too, but ~2000+ lines, a serializable API instead of React components, combines poorly with React slots (iframe/remote UI needed). I recommend it only when non-first-party plugins appear.

---

## D. Summary of decisions for the owner to confirm

1. Ordering: owner phases + within-phase `after/before` + tie-break by id + layout; no numeric priority; placement in the envelope (schemaVersion 3).
2. Registry: `definePoint/contribute` by ref + owner-prefix id (`<moduleId>/<local>`, decide `/` versus `#` as the boundary), check in GM compile, runtime as the safety net; integer revisions with several live revisions.
3. Failures: ContributionGuard + per-operation policy + quarantine + telemetry; do not promise security within one realm.

Open questions (I did not decide them myself): `/` versus `#`; the exact place of ordering (envelope v3 or payload); whether `layout` is needed in the MVP; checking the prefix rule against `owner.authority` in GM; a separate package for the guard.

Research limitations: some quotes were obtained through the fetch tool's retelling (marked), the Eclipse/Drupal/Gatsby/Strapi/Payload/Android/browser extensions pages were not loaded; "systemd cycle handling" is not confirmed by a source.
