# Slots in other frameworks and critique of the ordering model

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Slots in other frameworks and a critical revision of the ordering model (2026-12-19)

Labels: [V] - obtained in this session from a primary source (the page is given; quotes passed through a fetch tool, that is, a small summarising model, verbatimness is not guaranteed, but the quotation marks are taken from its output); [K] - from general knowledge, NOT re-checked; [M] - my opinion/conclusion. What could not be checked is marked explicitly.

Previous reports: plugin-order-registry-isolation.md (recommendation: owner phases + after/before within a phase + toposort + layout), slots-dx.md. Here: a critique of that recommendation.

---

## 1. How order and conflicts are resolved in other systems

The main question: WHO resolves order and conflict. Summary by the deciding party.

### 1.1 Table (who decides, mechanism, fact)

| System | Who decides the order | Mechanism | Source |
|---|---|---|---|
| IntelliJ Platform | plugin author (relative, soft) | `<extension id=".." order="first\|last\|before X\|after X">`; the id is needed so it can be referenced | [V] plugins.jetbrains.com/docs/intellij/plugin-configuration-file.html: `id` - "Unique extension identifier. It allows for referencing an extension in other attributes, for example, in `order`."; `first` - "orders the extension as first. It is not guaranteed that the extension will be the first"; `before` - "orders the extension before an extension with the given `id`". This page says nothing about cycles and unknown ids (not checked). |
| Jenkins | author (number) | `@Extension(ordinal=N)` | [V] javadoc.jenkins.io/hudson/Extension.html: "Extensions will be sorted in the descending order of the ordinal"; default "0.0". Note: in Jenkins it is ascending in importance (bigger = earlier), in Atlassian the reverse. |
| Atlassian web-item | author (number) | `weight`, section `location/section` | [V] developer.atlassian.com/server/framework/atlassian-sdk/web-item-plugin-module/: "Items are displayed top to bottom or left to right in order of ascending weight"; default "1000"; "The weight is incremented by 10 for each in sequence so that there is ample space to insert your own sections and links." |
| Drupal hooks (11.2+) | module author, relative | `#[Hook(..., order: Order::First/Last \| new OrderBefore(modules:[..]) \| OrderAfter(...))]`, plus `#[ReorderHook]` for others' hooks | [V] drupal.org/node/3493962 (change record): "If multiple modules say they want their hook to run first, the one that is last in module order will be first." Example: B and C both First -> order C, B, A. Reorder "happen after all Order operations". That is, even in Drupal a "first" from two authors is resolved by a third rule (module order). |
| Drupal render arrays `#weight` | author (number) | numeric weight | [K] not confirmed: the render-arrays page did not answer about `#weight` (only `#sorted`). |
| Vite | author coarsely (bucket), user finely (array order) | `enforce: 'pre'\|'post'` | [V] vite.dev/guide/api-plugin: 7 buckets: Alias, user pre, core, user without enforce, build, user post, post-build. |
| Nuxt layers | user (position in `extends`, directory alphabet) | layer priority | [V] nuxt.com/docs/4.x/guide/going-further/layers: "Layers with higher priority override layers with lower priority"; auto-scanned `~~/layers` "sorted alphabetically (Z has higher priority than A)"; in `extends` "first entry has higher priority"; to control the order they suggest numeric directory prefixes (`2.a-layer` > `1.z-layer`). Arrays (`css`) are concatenated, for the rest the higher layer wins. |
| Nuxt modules | author declares dependencies | `moduleDependencies` (replacement for `installModule`) | [V] nuxt.com/docs/4.x/api/kit/modules: the dependent's setup "runs after all dependencies are initialized"; `installModule` deprecated. A "before/after" order between modules is not described on the page. |
| Django | user (order of `INSTALLED_APPS`) | first wins | [V] docs.djangoproject.com/.../settings: "the application listed first in INSTALLED_APPS has precedence" (templates, static, management commands, translations). |
| Backstage (new frontend system) | user/config | enabling order, to the end of the list | [V from slots-dx.md] |
| Medusa admin | user (Layout Configurations) | `before/after` removed | [V] docs.medusajs.com/learn/fundamentals/admin/widgets: "As of Medusa v2.17.2, the `.before` and `.after` suffixes have been deprecated in favor of Layout Configurations". |
| Shopify Checkout UI extensions | merchant (editor) | targets: static (cannot be moved) and block (the merchant positions them) | [V] shopify.dev/docs/api/checkout-ui-extensions/latest: static - "can't be moved or repositioned"; block - "Flexible placement targets that merchants can position using the checkout and accounts editor"; `default_placement` - initial place at installation; "Merchants can add up to three extensions to the same block target location." The bundle limit "can't exceed 64 KB"; runs in a Web Worker without DOM; `network_access` - a capability. |
| VS Code | author, within the owner's group | `group@number`, `navigation` always first | [V from the previous report] |
| Web Components `<slot>` | DOM order at the consumer | document order | [V] MDN: elements with `slot="x"` are rendered into the slot; "slotchange" when the assigned nodes change. There is no explicit description of order (in practice = light DOM order [K]). |
| Vue Teleport | mount order | "Content is simply appended in mount order" | [V] vuejs.org/guide/built-ins/teleport.html. The target must already exist; `defer` (3.5+). Order = mount order, that is, non-deterministic with asynchronous loading. |
| Vue slots | consumer (parent) | named/scoped slots; content is compiled in the parent's scope | [V] vuejs.org/guide/components/slots.html. There is no concept of "many contributors into one slot": a slot = one template from one parent. |
| Vue provide/inject | nearest provider | "Closest provider wins"; Symbol keys against collisions; `app.provide` for plugins | [V] vuejs.org/guide/components/provide-inject.html |
| Svelte 5 | consumer | snippets as props, `{@render x?.()}`, `Snippet<[T]>` | [V] svelte.dev/docs/svelte/snippet; "Slots are deprecated in Svelte 5 in favor of snippets". Also one-to-one. |
| Astro | consumer | `<slot name>`, `slot="x"`, `<Fragment slot>` | [V] docs.astro.build; "Named slots must be immediate children", fallback is not shown if an empty slot is passed. |
| Qwik | consumer | `<Slot name>`, `q:slot` | [V] qwik.dev/docs/components/projection/: unprojected content goes into a hidden `<q:template>`; Slot only inside `component$()`; do not render `<Slot/>` conditionally when there is context. |
| Angular | consumer; for DI contributions - provider order | `<ng-content select>`, `multi: true` | [V partially] angular.dev/guide/di/defining-dependency-providers: "multi: true" gives an array; "The page does not explain how the values are ordered" - the order in the array is not officially described on the checked page. The page did not show `ng-content` multi-slot [K]. |
| Obsidian | plugin load order, no slots | `onload()/onunload()` | [V partially] docs.obsidian.md: onunload - "Resources the plugin uses must be released here"; the page did NOT confirm `register*` auto-cleanup. |
| Figma plugins | no UI slots for contributions, the plugin is run by the user | sandbox (main thread without browser APIs) + iframe UI, message exchange | [V] developers.figma.com/docs/plugins/how-plugins-run/ |
| Eclipse e4 | fragment author | `positionInList` first/index/before/after by id | [K/partially] search found forums with `positionInList="first"` and `after=additions`; the wiki page on fragments has no syntax. Not verified. |
| Salesforce Lightning, Solid, Joomla, Rails engines, Jenkins ordinal outside javadoc, Atlassian beyond web-item | - | - | Salesforce docs returned an empty page/403; Solid 404/403; Joomla, Rails: not checked. What I know from general knowledge: in Salesforce an admin arranges components in Lightning App Builder, the developer only declares `targets` in `js-meta.xml` [K]. |

### 1.2 Conclusions from the table [M, based on the listed facts]

1. There are two fundamentally different families. (a) "A slot = a place where ONE consumer puts a template" (Vue/Svelte/Astro/Qwik/Angular ng-content/Web Components). This is not an extension point: there are never many contributors, the question of order does not arise. Our case is the second family: (b) "an extension point = a collection of contributions from many independent authors" (IntelliJ, VS Code, Grafana, Backstage, Medusa, Shopify, Atlassian, Jenkins, Drupal). From family (a) we can take only the slot contract (typed parameters - scoped slots/`Snippet<[T]>`, fallback, "the slot may be left unfilled"), order and conflicts are not resolved there at all.
2. Systems with a large number of third-party authors UNKNOWN to each other, where the end user sees the result (Shopify, Medusa, Salesforce [K]), give the final word to the user/merchant/admin and limit the author: `default_placement`, the "three extensions" limit, static targets. Systems where the author sets a relative order by referencing another contributor's id (IntelliJ, Drupal, Eclipse, systemd) live in an ecosystem with review/curation and shared ids; and even so IntelliJ writes outright that first/last are "not guaranteed". This is a conclusion [M], not a proven law: I have no data on the frequency of problems at IntelliJ.
3. Numeric weights (Atlassian, Jenkins, VS Code `@n`, WordPress) have lived long because they are simple, but two systems with opposite sign (Jenkins: bigger=earlier; Atlassian: smaller=earlier) show: numbers are not self-documenting. Atlassian itself acknowledges the problem of "insertion between" and treats it with a step of 10 and a default of 1000. This is the equivalent of our "phases", only without a vocabulary.
4. Identity/priority conflicts are resolved differently: Django - the first wins; Nuxt - the first in `extends`/the alphabetically higher one; Drupal - "the last in module order ends up first"; Vue inject - the nearest; Backstage - an error or an explicit override. No system silently chooses by "installation time". The common trait: the conflict rule is documented and does not depend on chance.
5. Order by mount order (Teleport) is the only one that is explicitly non-deterministic with asynchronous loading; for SSR it is a source of hydration mismatches [M: conclusion, not verified by experiment].
6. Dynamism: IntelliJ requires the point to have the `dynamic="true"` attribute and either re-reading of extensions on each use or an `ExtensionPointListener` [V: plugin-extension-points.html]. Obsidian requires releasing resources manually in `onunload`. So "install/remove without restart" is a property of the point's contract, not a free bonus.

---

## 2. Critical assessment of our model

The model: owner phases (3-5) + optional `after/before` within a phase + deterministic toposort (tie-break by id) + an optional user layout on top.

### 2.1 Concrete failure modes

1. Cycles on joint installation. Plugin A: `after: [B]`, plugin B (another vendor): `after: [A]`. Both are valid locally, the cycle appears only on a specific installation combination. Outside our control, not reproduced in each author's tests. The previous report's policy `quarantine-members` (throw out the SCC members) is dangerous: a UI contribution disappears because of an ordering HINT. An ordering hint must not affect presence. More correct: on a cycle, drop edges (not vertices), fall back to canonical order and emit a diagnostic. [M]
2. Instability when a plugin is added/removed. Tie-break by id means: a new plugin `acme/x` without constraints is inserted alphabetically into "default" and shifts its neighbours; the user sees that items jumped after installing an unrelated plugin. Adding a constraint edge can reorder unrelated vertices too under Kahn with a priority queue. This is not a bug but a property: the total order is computed anew. It is cured only by the user having a fixed arrangement (layout), with the canonical order being only the "initial placement". Hence: layout is not an "optional top", but what makes the order stable for the end user AT ALL (Medusa and Shopify arrived at the same). [M]
3. The fight for first place. Any word "first/early" will be taken by everyone. Evidence: Drupal has to resolve "two want First" with a separate rule [V]; Atlassian sets default 1000 and asks for a step of 10 [V]; on WordPress "everyone takes 10 or 9999" is an opinion from the previous report, not checked. Phases with 3-5 values only make the number of "ranks" 3-5, the fight becomes fiercer (fewer gradations), not weaker. It is cured by: not giving third-party authors the extreme phases at all (`first/last` only for the owner/host), a limit of contributions per plugin per point (in the spirit of Grafana's `limitPerPlugin` [V from slots-dx.md]), and the fact that the result is overridden by layout anyway.
4. Unknown plugins cannot reference each other. `after: ["acme/billing/invoice-widget"]` requires knowing someone else's id, which gets renamed over its lifetime. This is a hidden public API link: the contributor's id becomes a public contract. It breaks the independent development that we declare as a goal. In IntelliJ it works because the ecosystem is ~hundreds of known plugins with a shared Marketplace [M]; we have "hundreds of modules" and an open number. Better: allow `after/before` to reference only (a) anchors PUBLISHED by the owner of the point (for example `anchor:primary-actions-end`), and (b) contributions of the same vendor/namespace. A reference to someone else's contribution is either forbidden or considered an unstable hint. [M]
5. Cross-vendor dependencies. Ordering != dependency (systemd distinguishes them [V from the previous report]). The author is tempted to express "my widget requires someone else's" through `after`. These two axes must be kept separate, otherwise after the other plugin is removed ours silently breaks.
6. Testing. A plugin author cannot test the order against unknown others. Each `after/before` adds combinatorics. Needed: a shuffle-invariance property test (in the plan), a snapshot of the resulting order of a reference composition, `explain()`. But responsibility for an acceptable result then lies with the owner of the point, not the authors - in the "phases only" model there is nothing to test.
7. The phase vocabulary is a public contract. Adding a phase shifts things; removing one breaks all contributions that used it; renaming too. Any meaning of a phase ("early") blurs over time. It is the same numeric priority, only with 5 values, and a revision process is needed. [M]
8. Two different purposes under one mechanism. In our own probe tables: for UI contributions order is presentation (menus, tabs); for Decorate/Replace order is semantics (outer/inner wrapper, security). The previous report itself states that after/before are forbidden for Decorate. So a SINGLE order model is not needed: what is needed is a declaration of the point's mode.
9. Contribution identity must be stable, otherwise everything above (after/before, layout, telemetry) breaks. This is the most persistent requirement and we already half have it (id with an owner prefix, duplicate -> `duplicate-contribution-identity`) [V from the previous report].

### 2.2 Comparison of alternatives

| Model | Pros | Cons / failures | When it fits |
|---|---|---|---|
| A. Ours: phases + after/before + toposort + layout | expressive; no global numbers; deterministic | items 1-7 above; many surfaces (phase, 2 edge lists, cycle policy, layout); ~550-650 lines by the previous estimate [M] | curated ecosystem; chains |
| B. IntelliJ style (`first/last/before id/after id`, without phases) | one small vocabulary; familiar; `first/last` honestly "not guaranteed" | the same cycles and cross-vendor ids; no protection against the "first" race; but the absence of phases simplifies | when there are hundreds of plugins but review is centralised |
| C. Numbers (Atlassian weight, Jenkins ordinal, VS Code `@n`) | trivial to implement and explain; no cycles at all; flat sorting; no foreign ids | weight race; no self-documentation (different signs); insertion "between" needs gaps; a number is a public contract forever; but does NOT require knowing others' ids | simple menus/sections with one author or curators |
| D. Pure owner/user (Medusa, Shopify) | no conflicts between authors; honest | no "good out of the box" order; a persisted layout is needed; not applicable to headless chains | UI composition that a human moves anyway |
| E. "A slot = a set, there is no order" (React keyed set, DOM order) | simplest of all, a cycle is impossible; the consumer sorts by metadata itself (title, group) | without any key the order is "random"; a deterministic canonical one (by id) is needed, otherwise SSR/snapshots are unstable | side widgets where order does not matter |

[M] Observation: B and C are essentially the same relation (A < B), only a "number" is global and without foreign ids, while "before/after" is local and with foreign ids. Phases (A) = coarse numbers, so A is C+B together, that is, the worst of both by the number of concepts. For UI slots the complexity of A does not pay off.

### 2.3 Recommendation: a MINIMAL model without future refactoring

Principle [M]: order is the policy of the POINT (already adopted by us [V]: "17 | Retain: Add cardinality, order and conflict are point-owned"). The contribution author only gives an optional hint; the presence of a contribution NEVER depends on the ordering hint; the result is always complete and deterministic.

Step 0 (mandatory now, irreversibly significant):
1. A point declares `ordering` as a closed enumeration of modes (and the point revision fixes it): `"set"` (default: order is not guaranteed by the contract, the consumer receives a canonically sorted list), `"grouped"` (the owner publishes `groups` - an ordered vocabulary; a contribution chooses a group; canonical order within the group), `"chain"` (only for semantic chains: outer/default/inner phases, no foreign references).
2. Canonical order (the ONLY one, documented, not changed without a revision): (group index, then contribution id by code point). Not the order of installation/loading/mounting.
3. The contribution envelope has one optional object `placement` (keys fixed by the schema; schemaVersion 3, since the key set is strict [V]): for now only `placement.group?: string` is allowed. The keys `after`, `before`, `weight`/`order` are reserved: the validator answers "reserved, not supported" (rather than silently ignoring, otherwise authors will start writing them "just in case" and acquire behavioural debt).
4. The user/owner layout layer is host data, not contribution data: `layout: { pointId, revision, order: contributionId[], hidden: contributionId[] }`, applied on top of canonical order; new contributions not in the layout are appended to the end of their group in canonical order; references to absent ids are kept as "tombstones" and break nothing. This is the very component that solves the instability problem (item 2.1.2).
5. Diagnostics instead of refusal: `ordering.unknown-group` -> for optional the contribution goes into `defaultGroup` with a diagnostic, for required - refuse (as already done with unknown point [V from the previous report]).

Step 1 (on demand, additive, reversible): `after/before` ONLY onto anchors published by the owner of the point (`anchors: [...]` in the declaration), plus onto contributions of one's own namespace. Cycles: drop edges, not vertices. No references to others' contributions without an explicit `stable` mark from the owner.

Step 2 (on proven need): do NOT introduce numeric weights; if ever required - as `weight` within a group with gaps, but held by the owner, not the authors.

What to put into the envelope NOW even if not yet used [M]: (1) `placement` as an object (we extend without changing the shape), (2) a stable `id` with an owner prefix (already present), (3) the schema validates `placement` strictly: unknown keys = error, reserved = "reserved" (so a future addition does not conflict with something authors have already invented), (4) in the point declaration the `ordering` field and the revision. That is all. Do NOT put into the envelope: onCycle, layout, numbers, phase names "first/last" for third parties.

Reversible / irreversible:
- Irreversible (expensive to change after third-party plugins appear): (a) that order belongs to the point, not the plugin; (b) the canonical tie-break (changing it rearranges everyone's UI); (c) the stability and format of contribution ids, on which layout and telemetry hang; (d) the principle "an ordering hint does not affect presence"; (e) group names in published points (this is a public vocabulary); (f) that "chain" slots are separated from UI slots.
- Reversible/additive: after/before onto anchors; wights; cycle policy; layout editing UI; `explain()`; contribution limits per plugin; the `grouped` mode -> adding groups in a new point revision.
- Keys CANNOT be removed later without breaking; adding is possible. So "give less now" is safer: lifting a restriction is cheap, introducing one is expensive (consistent with your MVP rule: breaking is allowed, but without legacy and without parallel variants).

Honest assessment compared with the previous recommendation [M]: the previous recommendation is not wrong, but it is excessive for the first release and mixes two purposes (UI order and semantic chains). I like phases only as `groups` (the same as VS Code `navigation`/groups [V]) for UI. The main correction: the cycle policy (do not exclude a contribution), a ban on references to others' contributions, and "layout" stops being an option. LOC [M, rough]: modes + groups + canonical sorting + `placement` validation ~150-250; layout application (pure function + tombstones) ~100-150; tests (shuffle invariant, unknown group, reserved key, layout merge) ~150-200. Total ~400-600, i.e. comparable with the previous estimate, but the concept surface is smaller; after/before (~+150) are deferred.

---

## 3. What else we may be missing (large ecosystem) and what needs a spike before development

Legend: SPIKE - research/prototype before building; DEC - an owner decision, without a prototype; LATER - deliberately postpone, but reserve a place in the contract.

| # | Topic | Risk / fact | Needed |
|---|---|---|---|
| 1 | Versioning of the slot contract across plugin generations | We have point revisions (several at once [V previous report]). Grafana's experience: the point API was broken several times, `getPluginExtensions` was removed in Grafana 12 [V slots-dx.md]; Shopify: a version is supported for at least 12 months, deploying one older than 12 months is blocked [V]. Question: how many revisions do we keep, who migrates, what happens with no compatible revision (refuse/omit already exist) | SPIKE (support policy for N revisions + adapters; 1 real consumer) |
| 2 | Dependencies between plugins | Ordering != dependency; Nuxt moved to explicit `moduleDependencies` with optional dependencies [V]. A separate `requires/optional` in the manifest is needed, not via order | DEC + SPIKE on the resolver |
| 3 | Uninstall/cleanup | IntelliJ: the point must be `dynamic`, otherwise a restart is needed [V]; Obsidian: release resources manually in `onunload` [V]. Leaks of subscriptions, listeners, DOM | SPIKE (lifecycle + ownership-tracked disposables in the host; live unload prototype) |
| 4 | State ownership | Who stores a contribution's state on remount/reorder (keys as in React: stable id = identity). Plugin state on removal: delete/archive? | DEC + SPIKE (related to #3, #11) |
| 5 | i18n | Contribution strings: from the plugin package or from the owner? Fallback language; sort order by title depends on locale (if ever "sort by title") - so canonical sorting is by id, not by title | DEC |
| 6 | Theming / styles | Vue: the child's `<style scoped>` does not apply to slot content [V]; Shopify isolates UI in a Worker without DOM altogether [V]. Which level of style isolation: CSS variables, Shadow DOM, nothing? We have styling-deep.md | SPIKE (relying on the already done styling-deep) |
| 7 | A11y | Slot order = focus/reading order (visual order and DOM must match); a user layout must not break tab order; contributions need a `label`; a slot without contributions must not leave empty landmarks. WCAG references were not re-checked here [K] | DEC (rule: DOM order = visual) + contract test |
| 8 | Performance budget per slot | Shopify: bundle no more than 64 KB, rate limits [V]; Grafana: `limitPerPlugin` [V]. Needed: a limit on the number of contributions, lazy loading (Backstage `loader: () => import`), render time, "a slow contribution does not block the slot" | SPIKE (measurements with 50-200 contributions) |
| 9 | SSR / hydration | Mount order (Teleport) is non-deterministic with async [V fact, conclusion M]; the Teleport target must exist before mounting [V]; Qwik: `Slot` restrictions [V]. Requires deterministic canonical order (from item 2.3) and data loading order on the server | SPIKE (whether SSR is needed at all - clarify) |
| 10 | Plugin-plugin communication | Direct imports create hidden coupling; Vue gives `provide/inject` with Symbol keys [V], Grafana - immutable context [V slots-dx]. A single path is needed: through the owner's contracts/events, not through the ids of others' contributions | DEC |
| 11 | Capability / rights | Shopify: network only through the `network_access` capability [V]; Figma: sandbox without `fetch`/DOM, network limited by the manifest [V]. What a contribution may do: network, storage, reading the point context. The previous report: "a permission model before third-party plugins - avoid" (agent's opinion). I would NOT build the model now, but would RESERVE `capabilities` in the manifest and give contributions nothing outside the point context | SPIKE later; LATER (reserve the field) |
| 12 | Telemetry | A single event contract was already proposed in the previous report (without PII). Needed: contribution id and point revision + reason for not showing (order/compatibility diagnostics) | LATER, low risk |
| 13 | Hot update and slot consistency | Live module updates: the slot must re-render atomically (one "plan" -> one render), without intermediate states "half the contributions are from the old version". We have the GM plan with a digest (deterministic compilation [V]) - convenient: swap the whole plan. IntelliJ solves it through `ExtensionPointListener` [V] | SPIKE (prototype of plan swap + keyed reconciliation + state preservation) |
| 14 | Identity conflict | Policies differ in other systems (Django the first wins; Backstage error/override; Nuxt by layer priority [V]). Ours: duplicate -> batch refusal [V]. A policy is needed for the case "the same id arrived from two plugins at installation" (refusal/override by the owner) | DEC |
| 15 | Slot cardinality | Single-occupant vs list vs "no more than N" (Shopify: 3 [V]). Must be part of the point declaration along with `ordering` | DEC (part of the point declaration) |
| 16 | Explainability / DX | Backstage app-visualizer [V from slots-dx], our `explain()` from the previous report. With hundreds of plugins, support is impossible without "why is this contribution here/absent" | include in MVP, low cost |
| 17 | Security and fault isolation | The previous report covers guard/trust-tier; I do not repeat it. The key point: UI without isolation = full trust in the plugin (Figma/Shopify isolate, Vue/Svelte do not [M]) | already covered, SPIKE on sandbox if untrusted third parties are needed |

SPIKE before development: 1 (contract versions), 3/4 (lifecycle and state), 8 (budget), 13 (hot update), 9 (SSR, only if needed), 6 (styles - partly exists already). DEC without a prototype: 2, 5, 7, 10, 14, 15. LATER with a place reserved in the contract: 11, 12.

---

## 4. The bottom line in one sentence

Do not build a universal `after/before + toposort` from day one. Fix: order belongs to the point, the order mode is declared by the point (`set | grouped | chain`), canonical order = (group, id), an ordering hint does not affect presence, `placement` is a strict object with reserved keys, and a user layout is the mandatory stabiliser. Add relative `after/before` later, only onto the owner's anchors, if a real need is confirmed.

## 5. Limits of the check
- The fetch tool summarises pages with a small model; quotes in quotation marks are from its output.
- Not confirmed: IntelliJ behaviour with cycles/unknown ids; Drupal `#weight`; Eclipse e4 positioning syntax; Angular order of multi-providers; Salesforce; Solid; Joomla; Rails engines; Atlassian outside web-item.
- The statements about the "weight race" in WordPress and "in Medusa/Shopify this is the result of experience with conflicts" are an interpretation, not claims of the projects themselves (Medusa does not directly write the reason for dropping before/after, only the fact of deprecation [V]).
