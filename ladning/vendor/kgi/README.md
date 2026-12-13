# Vendored Kaspa Graph Inspector renderer

Original repository: kaspa-live/kaspa-graph-inspector, pinned `85da9f7227a49a34fa856cc02acaf79cb31dec87` (ISC; see LICENSE). The provenance-only import in commit `8a313b3355a0abd841e9bb3159146f309fb41fb1` preserves the original 15 source files. UPSTREAM.json records their original blob hashes.

The landing uses the original TimelineContainer, BlockSprite, EdgeSprite, HeightSprite, Theme and Pixi/CreateJS animations. No second graph geometry or replacement rendering engine. No old KGI API server, original MUI/CRA app, replay datasets or original network/branding is used.

Adaptations: remove unused MUI theme type dependency; keep DAA labels bigint; resource disposal, per-renderer texture caches, bounded scene recreation on resize/theme/restore, selection/edge animation lifecycle fixes; original rendering and timeline formulas retained. The small renderer.ts hosts the original scene in a React-owned canvas. Qaspa's application adapter provides the bounded real blocks, stable presentation IDs, local topological heights using the original KGI max-parent-height + 1 rule (window-relative, not chain height), true parent edges and neutral colors when consensus color is unavailable. Exact dependencies are selected from upstream's package-lock, closed over required/optional/peer dependencies. Root landing pnpm lock remains unchanged; use `pnpm kgi:install`. Runtime only, no install scripts.

Preview and /dag/ share the same component, theme and data source. Keep changes to the imported files minimal, record upstream pin on updates, and rerun the real browser and node qualifications.
