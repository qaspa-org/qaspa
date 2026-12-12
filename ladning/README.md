# Qaspa landing

An independent static Next application based on the complete ReviewRouter homepage source at `1a2548ead3fb00d7b5f23428fe29ae80ceec8558`. The original landing layout, CSS, theme system, GhostFibers, count-up, carousel/dialog, FAQ and future video integration are retained. This app does not run Qaspa nodes or services, use credentials, or require a database.

## Run locally

Use Node 22.19+ (CI uses Node 26.11.1 as in the donor) and pnpm 11.28.7.

```sh
cd ladning
pnpm install --frozen-lockfile
pnpm dev
```

For release-like visual QA:

```sh
pnpm typecheck
pnpm test
pnpm build
pnpm exec playwright-core install chromium
pnpm e2e
```

The E2E runner serves the actual exported `out/` directory on a loopback port and records desktop/mobile screenshots into `visual-qa/`. `pnpm preview` serves the static export for manual inspection. No deployment occurs.

## Content and artwork

Read [PLAN.md](PLAN.md) for the claims ledger and visual mapping. Keep all diagrams clearly conceptual; the source is not a live network explorer. Set a Qaspa-specific playback ID in `home-hero-video.tsx` only when an approved video exists. With the current null ID the 16:9 frame displays a local architectural illustration, with no player or external media request. The Q mark is a provisional landing-specific identity, not a decision about final project-wide branding.

## Source preservation

The complete original homepage component set was imported in the draft's first template commits and adapted in place. Original landing CSS, count-up and motion observer retain donor content; shell/theme and carousel use the donor structure and local dependency closure. Product-specific ReviewRouter screenshots, auth, backend and commercial pages are not included. See NOTICE and adjacent vendor/font licenses. The lockfile is the dependency closure of the donor's pinned lock; no donor workspaces, private packages or services are required.
