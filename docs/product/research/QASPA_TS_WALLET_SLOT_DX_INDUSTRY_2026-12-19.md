# DX of slots and extension points with a large number of contributions (agent report, 2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. The source lists not verified: react-slot-fill, Module Federation, Strapi/Payload, Kubernetes; Eclipse only partly.

Verified against primary sources: VS Code, Backstage, Grafana, Medusa, WordPress add_action; Eclipse partially; not verified: react-slot-fill, Module Federation, Strapi/Payload, Kubernetes.

## Facts

VS Code (https://code.visualstudio.com/api/references/contribution-points, https://code.visualstudio.com/api/references/activation-events)
- Contributions and activation events are declared in package.json. Order within a menu group: the `@<number>` suffix (`"group": "myGroup@1"`), `navigation` is always on top. Visibility: `when` expressions. Since 1.74 activation events are derived from `contributes` automatically. The `*` event is recommended only if nothing else fits.

Backstage, new frontend system (https://backstage.io/docs/frontend-system/architecture/extension-blueprints, .../extensions, .../building-apps/app-visualizer)
- A contribution is created with a blueprint: `PageBlueprint.make({ params: { path, loader: () => import(...) } })`. Custom blueprint: `createExtensionBlueprint({ kind, attachTo: { id, input }, output, factory })`. Typed data refs: `createExtensionDataRef<string>().with({ id })`. Id format: `[<kind>:][<namespace>][/][<name>]`, namespace defaults to the plugin id. An extension attaches to exactly one input. Duplicate ids: error or override. Enabling via config puts the extension at the end of the list. There is an app-visualizer (tree/graph/detailed/text). The documentation marks the system as alpha.

Grafana (https://grafana.com/developers/plugin-tools/how-to-guides/ui-extensions/register-an-extension.md, .../create-an-extension-point)
- Contribution: `new AppPlugin().addLink({ title, targets: [PluginExtensionPoints.DashboardPanelMenu], path })`, `.addComponent(...)`. Consumer: `usePluginLinks({ extensionPointId, context, limitPerPlugin })`. The point id carries an owner prefix (`grafana/` or `{plugin-id}/`). Contributions must be listed in plugin.json (drift between code and metadata). The context is immutable. The API was broken several times (extensionPointId -> targets, getPluginExtensions removed in Grafana 12).

Medusa admin (https://docs.medusajs.com/learn/fundamentals/admin/widgets)
- `defineWidgetConfig({ zone: "product.details" })`, the id is by default derived from the file path; a prefix against collisions is recommended. The zone suffixes `.before/.after` are deprecated since v2.17.2: widgets go to the end of the zone, and the user changes the position via Layout Configurations.

WordPress (https://developer.wordpress.org/reference/functions/add_action/): default priority is 10, equal priorities run in the order they were added.

## What scales / what hurts
- Scales: declaring contributions without running code; auto-generation of boilerplate declarations; owner prefixes in ids; a blueprint per contribution kind; typed payload via ref; a dev visualizer of the tree.
- Hurts: ordering (Backstage: to the end of the list; Medusa dropped before/after); id collisions; drift between metadata and code (Grafana); frequent breaking API changes; limits on contributions per plugin (`limitPerPlugin`).
- Agent's opinion (not verified against a primary source): WordPress suffers from untyped string hooks, numeric priorities (everyone takes 10 or 9999) and hidden coupling.

## Recommendations on top of @extension-foundation/core (agent's opinion)
1. Typed `defineSlot` / `contribute` (~150-300 lines).
2. Manifest lint in CI: id uniqueness, existence of the point, revision compatibility (~200-400).
3. `explain()` - a text dump "point -> contributions -> who was rejected and why" (~100-250); a UI overlay later.
4. Contract test kit at 10-20 contributions (~150-300).
Avoid: numeric priorities as the main mechanism; id codegen before typed refs; a permission model before third-party plugins; old and new API in parallel.
