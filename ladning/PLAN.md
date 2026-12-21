# Qaspa landing — content, motion and transfer plan

Status: draft implementation brief, 11 December 2026. Scope: standalone homepage in `/ladning` (owner-requested spelling). No consensus, wallet, service, release or production deployment changes.

## Positioning and editorial system

Primary audience: people who care about long-term self-custody, PoW miners/operators, protocol researchers and developers. English first. Headlines have no trailing full stops. Strong affirmative claims, short subheads, no speculative price/return, token sale, fake live statistics, imminent quantum attack or competitor-collapse claims.

Hero:
- H1: **The new era of / quantum-resistant money**
- Accent line: **Ownership from genesis**
- Lead: Qaspa is building independent proof-of-work digital cash with post-quantum spending from the first monetary output. No inherited classical balances. No initial wallet migration debt.
- Actions: Explore the protocol (in-page architecture), View source (Qaspa repository).
- Proof strip: ML-DSA · GHOSTDAG · Proof of work · Fair-launch design · Open source.
- Small status: In development · Controlled pilot evidence. No buy/download/mainnet CTA.
- Preserve original right-side 16:9 video frame and player integration. Null playback ID; never fetch or render a video player, poster, play affordance or ReviewRouter footage until a new Qaspa video is supplied. Show a Qaspa blockDAG illustration instead, explicitly conceptual.

## Section-by-section mapping to ReviewRouter homepage

| Template | Qaspa content | Visual/motion |
|---|---|---|
| Site shell | Qaspa wordmark, Protocol, Ownership, Roadmap, FAQ, GitHub, theme toggle | Same restrained sticky navigation, dark/light themes, mobile menu; no dashboard/auth |
| Hero | The new era of quantum-resistant money | Original cyan/lime AcidSquares backdrop, entrance animation, preserved video frame; reduced motion/static fallback |
| Engine / benchmark | **Ownership is the foundation** / No inherited migration debt | Original two-column metrics layout and count-up behavior, reframe as controlled-pilot evidence (1.5M+ real-PoW blocks and 3 nodes / 2 competing miners, no invented speed ratios); explicit scope/source |
| Insights / carousel | **A monetary architecture built to last** | Preserve Embla navigation, swipe, keyboard, pause, fullscreen and responsive aspect ratios. Five locally rendered concept diagrams: PQ authorization, parallel blockDAG, self-custody, mining, compatible privacy; label as architecture illustrations, never fake screenshots |
| Workflow | **From genesis to everyday payments** | Preserve numbered three-step grid: Mine → Own → Pay; use future-oriented wording for public release |
| Hosting cards | **Transparent by default / Private by choice** | Preserve paired cyan/lime cards: Stage B transparent PQ payments, Stage A optional one-time receiver invoices on same chain; transparent amounts, no claim of anonymity or complete privacy |
| FAQ | What makes Qaspa different? / Does quantum-resistant mean unbreakable? / Can I mine today? / Is Qaspa private? / Is mainnet live? | Original accordion; concise answers, status and links |
| Closing CTA | **Build the future of money** | Original gradient treatment; Explore source / Research library; no signup or invented community link |

## Claims ledger

- README vision + `docs/product/QASPA_MVP.md`: independent genesis, no imported classical monetary history, PQ authorization for payment/change/reward as intended release contract, self-custody, open PoW/fair launch intent. Not a final public genesis or verified public decentralization.
- `docs/product/research/LEGACY_L1_PQ_TRANSITION_ECONOMICS_2026-12-11.md`: legacy sunset/recovery trade-off; avoid unsupported competitor assertions. Say "No inherited classical-wallet migration debt", never "no future upgrades".
- README implementation inventory: ML-DSA-44/65/87 library; current transaction candidate ML-DSA-44; inherited Rusty Kaspa GHOSTDAG/blockDAG. No Qaspa TPS, confirmation-time, fee or comparative speed claims without measured Qaspa evidence.
- `docs/product/STATUS.md` closed shared pilot receipt: 1,512,200 real-PoW blocks, three-node/two-competing-miner default pilot, full-depth recovery and recovered-reward spend, controlled software profile; not public testnet/mainnet, physical ASIC performance or public decentralization. Link source at point of claim.
- `docs/product/UPGRADE_COMPATIBILITY.md`: first Stage A intended over unchanged released B consensus/relay; one-time receiver invoices, amounts public; no forced coin conversion to enable this feature. No claim of shipped PQ private receiving; classical stealth path not PQ.
- `docs/product/LAUNCH_READINESS_CHECKLIST.md`: distinguish code, controlled qualification, public testnet and mainnet. Whole-chain PQ assurance (including state commitments) still requires review. Avoid "quantum-proof", "unbreakable", absolute safety and absolute future upgrade promises.

## Implementation and acceptance

1. Pin donor ReviewRouter source at `1a2548ead3fb00d7b5f23428fe29ae80ceec8558`. Copy the complete homepage component set, stylesheet, motion vendor, fonts and homepage-relevant shell behavior; do not rebuild the visual design from scratch. Retain copyright/license/notice and vendor notices. Do not import unrelated backend, auth, commercial routes or donor screenshots/branding into public UI.
2. Isolate in /ladning with standalone package/config, local assets and no environment credentials, databases or API dependency. Keep component names and existing CSS classes for provenance/visual parity. Qaspa assets and links replace donor content; preserve parked video capability with no old ID.
3. Content review 1: information hierarchy and concise headlines; review 2: each factual claim checked against authoritative Qaspa docs; review 3: CTA/FAQ, desktop/mobile visual consistency, accessibility, theme, no donor leakage. Record exact results and gaps in PR, not fabricated independent approvals.
4. Build and browser acceptance: clean dependency install, build/type check, production preview, 1440px and 390px captures (both themes), no horizontal overflow or console errors, nav/FAQ/carousel/lightbox/theme interactions, reduced motion, no video network request, all local assets and valid external destinations. No deployment or merge requested; keep PR draft for owner visual review.
5. Screenshots only from the actual executed site, not mockups. If runtime or network is unavailable, record what is unverified rather than marking it PASS.

Estimate: 350–700 changed functional lines beyond verbatim copied template/assets; imported template ~2–4k LOC. Complexity 5/10; target reliability 9/10; initial confidence 7/10 (depends on isolated runtime and visual verification).
