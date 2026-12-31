# Qaspa landing

An independent static Next application based on the complete ReviewRouter homepage source at `1a2548ead3fb00d7b5f23428fe29ae80ceec8558`. The original landing layout, CSS, theme system, GhostFibers, count-up, carousel/dialog, FAQ and future video integration are retained. This app does not run Qaspa nodes or services, use credentials, or require a database.

## Run locally

Use Node 22.19+ (CI uses Node 26.11.1 as in the donor) and pnpm 11.28.7.

```sh
cd ladning
pnpm install --frozen-lockfile
pnpm kgi:install
pnpm dev
```

For release-like visual QA (after both frozen installs above):

```sh
pnpm typecheck
pnpm test
pnpm build
pnpm exec playwright-core install chromium
pnpm e2e
```

The E2E runner serves the actual exported `out/` directory on a loopback port and records desktop/mobile screenshots into `visual-qa/`. `pnpm preview` serves the static export for manual inspection. No deployment occurs.

Production builds run through the Qaspa web production workflow from protected `master`, with `NEXT_PUBLIC_EXPLORER_URL=https://testnet-explorer.qaspa.tech` and the same-origin Socket.IO fallback. In that build, the BlockDAG link and `/dag/` route lead to the Testnet Explorer. Publication requires `QASPA_WEB_AUTODEPLOY_ENABLED=true` and the configured production environment; otherwise the workflow only builds. The published commit is available at `/deployment-sha.txt` without caching. A permitted maintainer can select `landing` in the production workflow. Follow the [deployment and rollback runbook](../docs/deployment/WEB_AUTODEPLOY.md), including its publication freeze, before restoring an existing release.

## Content and artwork

Read [PLAN.md](PLAN.md) for the claims ledger and visual mapping. Keep all diagrams clearly conceptual; the source is not a live network explorer. Set a Qaspa-specific playback ID in `home-hero-video.tsx` only when an approved video exists. With the current null ID the 16:9 frame displays a local architectural illustration, with no player or external media request. The Q mark is a provisional landing-specific identity, not a decision about final project-wide branding.

## Source preservation

The complete original homepage component set was imported in the draft's first template commits and adapted in place. Original landing CSS, count-up and motion observer retain donor content; shell/theme and carousel use the donor structure and local dependency closure. Product-specific ReviewRouter screenshots, auth, backend and commercial pages are not included. See NOTICE and adjacent vendor/font licenses. The lockfile is the dependency closure of the donor's pinned lock; no donor workspaces, private packages or services are required.


## Live BlockDAG

The static landing requests only `GET /api/landing-dag` on its own origin. No direct node RPC, external data origin, credentials, or server-side Next runtime. The existing Go API registers the endpoint for a configured Qaspa address profile with a valid expected genesis. For the public site, use the verified `pq-testnet-2` index. It returns at most 64 recent indexed blocks and level-zero parent links, a sampled indexed block count, hashrate estimate, verified indexed UTXO sum, indexed BPS, up to eight recent indexed transactions and observation timestamps. One shared API cache, 200 ms shared graph refresh bound / five-second metric sampling. The graph never claims mainnet or all-time mined blocks. Both views mount the original Kaspa Graph Inspector canvas renderer: the same component and API adapter in compact preview and the separate static /dag/ page. Explore BlockDAG opens that page in a new tab. Existing Socket.IO new-block events wake the verified REST snapshot immediately (200 ms minimum cadence, retry while indexing catches up); three-second REST polling remains fallback. The static origin must also proxy /ws/socket.io/ to the existing socket service, or set NEXT_PUBLIC_DAG_SOCKET_URL to its configured HTTPS origin. No graph or monetary value is accepted directly from socket hints. Fullscreen follows original KGI App/Sidebar layout at scale 0.4, with no metric cards.

Production handoff (not a deployment): an operator must route the **exact** HTTPS path to the existing pilot API through authorized private connectivity, maintain existing request limits/TLS, verify /ready and the actual endpoint on the installed revision, then verify a newly mined block and real count. Do not expose the node or broad administrative API. Without the route/source the landing reports unavailable. Remove the route to roll back; no database migration.

`pnpm e2e` uses explicit deterministic fixture HTTP only for browser qualification. The existing Services live-chain harness builds the landing, compares the real API against independent node headers and SQL, then renders the actual local DevNet stream and observes real mining. Its evidence is separate from fixture tests and from installed pilot qualification. See `../docs/plans/LANDING_LIVE_BLOCKDAG_PLAN.md`.


Original KGI source and pinned dependencies: `../services/explorer/shared/live-ui/kgi/UPSTREAM.json`, its README and ISC LICENSE. The canonical shared UI is staged into the ignored `shared/live-ui/` directory by `pnpm kgi:install`; both apps build the same source. The 60-package runtime closure comes from the original npm lock; `pnpm kgi:install` installs it with `npm ci --ignore-scripts`. No CRA/MUI shell or replacement SVG renderer. The exact renderer is lazy-loaded in the browser, and the static route does not expose the node. Rust-indexer PR #95 preserves the Go API boundary; see the revised plan for Explorer activity contracts. Set `NEXT_PUBLIC_EXPLORER_URL=https://testnet-explorer.qaspa.tech` in the public landing build to wire block, transaction and graph links to the matching Explorer. Without it, transaction IDs remain readable without guessing a destination.

The existing Socket.IO new-block notification optionally carries a bounded `dag` header from a stream verified against `EXPECTED_GENESIS_HASH` and kaspa-devnet. Both clients display this node observation immediately, independently of indexer batching. REST remains authoritative for indexed history, amounts and acceptance, reconciles the bounded window, and catches missed notifications. Configure the socket service with the same expected genesis as the API/indexer; without that setting clients safely use the older hint-only path. No new service or database table is introduced.
