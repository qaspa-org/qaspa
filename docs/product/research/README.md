# Qaspa Research Library

**Updated 20 December 2026.** See the current owner decisions and profile-specific evidence below. **Retained combined-qualification baseline:** master `fc4da52ad2c1c1f696de4edec970ddd76a36c84c`, including merged Wallet #58 and the identified Mining/Core/Services baselines. Earlier source audits retain their exact cited revisions. **Status:** non-normative research and evidence archive. This library does not approve consensus bytes, activate features, add release gates or replace the MVP/Decision Register.

**Combined qualification:** the retained master baseline `fc4da52a` has a same-SHA H3→H4→H5 PASS: Mining run [48602394072](https://github.com/qaspa-org/qaspa/actions/runs/48602394072), Wallet H4 run [48602393953](https://github.com/qaspa-org/qaspa/actions/runs/48602393953), Services H5 run [48602393764](https://github.com/qaspa-org/qaspa/actions/runs/48602393764). H4 supplement passed; H5 verified the exact node/SQL/REST/browser money checkpoint and restart, with 7 browser tests passed and no skips/failures/flakes. All three retained artifacts identify the same source SHA. The separate full-depth pruning job was skipped by its path gate, so this is not a new full-depth qualification. The [critical synthesis §2](CRITICAL_RESEARCH_SYNTHESIS_2026-12-08.md) retains historical results; this baseline receipt supersedes its dated combined-mode status, not its source-specific findings.

## Decision review — 18 December 2026

Historical 18 December decision support, non-normative. Read signature-suite and group recommendations with the [20 December launch decisions](../OPEN_DECISIONS.md#launch-decisions-of-20-december-2026). State-commitment research retains its own scope.

- [PQ authorization suites, state commitment and network scale — decision review (18 Dec 2026)](PQ_SUITES_STATE_SCALE_DECISION_REVIEW_2026-12-18.md) — audit of the #90 payment/state formats, fresh lattice/standards/Kaspa evidence, adversarial critique, Standard and vault suite options, hash-width irreversibility, reward-consolidation and payout scale model, signature sharing per lock, T32 cost, rehearsal Testnet and open owner questions.
- [Security+ vault — user experience and integration scenarios (18 Dec 2026)](SECURITY_PLUS_VAULT_UX_AND_INTEGRATION_2026-12-18.md) — precedents (bech32/taproot rollout, account types, vault products, PQ accounts elsewhere), Main/Vault wallet model, 18 user/exchange/pool/hardware scenarios, minimums, integrator checklist and honest limits.
- [PoW and post-quantum ecosystem watch — baseline (18 Dec 2026)](POW_AND_PQ_ECOSYSTEM_WATCH_2026-12-18.md) — dated status of Kaspa's PQ fork and other PoW/reference networks, standards and cryptanalysis signals, monitoring sources, cadence and re-evaluation triggers.
- [UTXO state commitment and hash width — comparison (18 Dec 2026)](STATE_COMMITMENT_AND_HASH_WIDTH_COMPARISON_2026-12-18.md) — how a dozen networks commit to state, measured T32 vs MuHash cost, quantum collision/preimage widths with standards guidance, why a 48-byte root alone does not raise system security, depth-grinding bound, storage engineering plan and required measurements. Follow-ups on 18 and 19 Dec (§8, §9):
  - a flat-store design v2 with a measured prototype;
  - cold-disk Linux measurements at 10^8 UTXOs;
  - a proven memory bound against txid grinding;
  - an attack-surface table;
  - the hash-construction decision (keep keyed BLAKE2b);
  - an independent critique;
  - the study's recommended gated path (not an owner decision): MuHash at launch, T32 v2 behind gates, an aggregate floor F of about 1,000 to 2,000 bytes. The current direction is MuHash for the first Testnet, T32 research-only and QuHash the preferred Mainnet candidate subject to qualification, with the final choice [still open](../OPEN_DECISIONS.md#launch-decisions-of-20-december-2026).
- [Signature groups and transaction shape (18 Dec 2026)](SIGNATURE_GROUPS_AND_TRANSACTION_SHAPE_2026-12-18.md) — one witness per spent script, once-per-transaction 64-byte digest, cryptographic analysis, per-UTXO-change mass floor, output limit, coinbase merging; shows that, even once the 10,000-byte witness cap is raised, the hybrid vault fits only one input per standard transaction without groups.
- [Authorization model and default signature suite (18 Dec 2026)](AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md) — critical comparison with Kaspa's script opcodes, typed policy v1 (AND, k-of-n, timelocks, revealed path only), creation sunset at spend time, payload application signatures, ML-DSA-65 vs ML-DSA-87 adoption, hardware and capacity evidence. Later same-day reports supersede the decision review where they differ.

## Millennium assurance — 14 December 2026

[Selectable PQ signature profiles and blockchain capacity](PQ_SIGNATURE_PROFILES_AND_CAPACITY_2026-12-14.md) — fixed UTXO authorization, additional algorithms, actual dual-signature model and resource estimates; no Mainnet suite was selected at that date.

[QuHash versus canonical authenticated state and millennium monetary continuity](MILLENNIUM_QUHASH_ASSURANCE_2026-12-14.md): owner longevity objective, independently rederived bounds and conditional tree binding argument, pinned upstream Lean source and proof limits, full upstream benchmark matrix including contrary workloads, framed QuHash/migration analysis, executed symbolic reference model and receipt, signature diversity and pre-Mainnet evidence plan. The existing Testnet and Mainnet decision boundaries remain in force.

## Read this first

**Mainnet issuance, 20 December.** [Issuance and launch mining](MAINNET_ISSUANCE_AND_SLOW_START_2026-12-20.md) records the owner’s priority to limit absolute early farm earnings and preference for a six-month ramp. Starting rate, duration and compensation remain open. Earlier one-month scenarios remain available as controls. Testnet rules are unchanged.

**20 December.** Start with the [launch decisions](../OPEN_DECISIONS.md#launch-decisions-of-20-december-2026) and [evidence by profile](../STATUS.md#testnet-evidence-from-pr-90). The [13 December review](TESTNET_CHOICES_AND_MAINNET_REVIEW_2026-12-13.md) preserves the earlier alternatives. T32 is archived. The Testnet uses ML-DSA-44 per input and Mainnet targets ML-DSA-87.

Before repeating a measurement, check the [existing signature measurements](https://github.com/qaspa-org/qaspa/blob/5c29ce96e91d9eab9472a5e1b776c2279368db52/docs/product/research/fixtures/pq_signature_native_results.csv), [transaction size estimates](https://github.com/qaspa-org/qaspa/blob/5c29ce96e91d9eab9472a5e1b776c2279368db52/docs/product/research/SIGNATURE_GROUPS_AND_TRANSACTION_SHAPE_2026-12-18.md#L35-L60), [authorization options](https://github.com/qaspa-org/qaspa/blob/5c29ce96e91d9eab9472a5e1b776c2279368db52/docs/product/research/AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md#L81-L107) and retained CI results. Identify the missing workload, profile or platform. Primitive timings cannot establish whether a wallet can spend several mature rewards in one relayed payment.

Track new upstream facts in the [synchronization journal](../execution/UPSTREAM_SYNC_HISTORY.md). Distinguish a proposal, a prototype, node integration, trials, release and actual activation. Adoption is a separate decision.

1. [Current project status](../STATUS.md) — exact active PR heads/checks and accepted-vs-open directions.
2. [Testnet/Mainnet readiness checklist](../LAUNCH_READINESS_CHECKLIST.md) — concrete implementation and release evidence.
3. [This research index](README.md) — current decision-facing reports and historical/superseded reports.
4. [Cross-component decision impact](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) — who owns each question, when it matters and what can continue independently.
5. [Decision Register](../DECISION_REGISTER.md) and [Risk Register](../RISK_REGISTER.md) — canonical D/R items.
6. [Remaining Work & Acceptance Ledger](../REMAINING_WORK_LEDGER.md) — residual implementation and release gates, including D19's G0/P0-15 Public Testnet claim boundary.
7. [MVP plan](../QASPA_MVP.md) and the [Core PQ Payment v1 candidate in master](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/docs/protocol/PQ_PAYMENT_V1.md) — product scope and candidate bytes. Research documents are not normative protocol sources.

## Strategic research — legacy-chain PQ migration and monetary continuity

- [Legacy L1 post-quantum transition debt and monetary continuity (11 Dec 2026)](LEGACY_L1_PQ_TRANSITION_ECONOMICS_2026-12-11.md) — owner thesis, comparative evidence from BTC, ETH, BNB, XRP and SOL, with NEAR as an additional production comparator. Covers legacy ownership/rescue, freeze and recirculation, community dissent, measured migration costs, monetary/security-budget scenarios, **forced migration under threat of lockout as a major structural risk to financial sovereignty**, governance neutrality versus independent enforcement, the right to remain offline, counterarguments and Qaspa's clean-genesis differentiation. The [public ownership-first vision](../../../README.md#ownership-first-why-start-with-a-pq-genesis) records the owner's strategic position; the dossier separates that position from source evidence and retains the same product boundaries. This is a strategic evidence dossier, not a prediction of incumbent failure, an empirical exposure census, a new RQ/D-item, a protocol decision or a release gate.

## Decision memo — Qaspa-specific monetization

- **Start here:** [Qaspa monetization decision memo (13 Dec 2026)](QASPA_MONETIZATION_DECISION_MEMO_2026-12-13.md) — concise ranking of the most actionable routes for Qaspa: paid PQ integration pilot, local financing, institutional PQ sponsorship/research, and open-source milestones. Separates pre-mainnet revenue from post-mainnet adoption, sets practical next steps and explicitly lists exclusions. This does not approve external commitments or change fair launch.

## Strategic research — fair-launch funding and ecosystem economics

- [Fair-launch funding and the post-quantum market (11 Dec 2026)](FAIR_LAUNCH_FUNDING_AND_PQ_MARKET_2026-12-11.md) — dated non-normative research on grant eligibility, disclosed PQ investment, historical fair-launch funding mechanisms, potential paid open-source deliverables, financial boundaries and remaining market/adoption research. No funding award, partnership, listing, launch or protocol change is implied.

- [Market access, liquidity and independent trading (11 Dec 2026)](MARKET_ACCESS_AND_INDEPENDENT_TRADING_2026-12-11.md) — historical native listings and market-depth evidence, candidate venue risk screen, wallet swap commissions, independent operator economics, strict PQ settlement/bridge limitations and integration acceptance hypotheses. No listing, funds movement, agreement or protocol change.

- [PQ commercial products and buyer validation (11 Dec 2026)](PQ_COMMERCIAL_PRODUCT_VALIDATION_2026-12-11.md) — competitive landscape, public pricing anchors, existing Qaspa evidence and licensing boundaries, ranked reuse-first paid-pilot options, delivery economics, candidate buyer categories and demand-validation stop criteria. No actual buyer, contract, product-market fit or approved implementation.

- [Funding access, investor routes and entity boundaries (11 Dec 2026)](FUNDING_ACCESS_AND_ENTITY_BOUNDARIES_2026-12-11.md) — target-specific funding routes, capital instruments, separation of protocol/business/operator, Moldova/EU admission boundaries, IT Park tax illustrations and diligence packet. No applications, legal decision or incorporation.

- [Miner economics and evidence-led user adoption (11 Dec 2026)](MINER_AND_USER_ADOPTION_ECONOMICS_2026-12-11.md) — dated hardware, operator-fee and launch-adoption evidence, mining cost and pool revenue sensitivity, independent operator and user acquisition/retention measures. RQ-18/19 remain authoritative; no mining, pool or launch decision.

- **Decision-facing synthesis:** [Monetization strategy and evidence-led roadmap (11 Dec 2026)](QASPA_MONETIZATION_STRATEGY_AND_ROADMAP_2026-12-11.md) — ranked 14 funding/revenue/adoption hypotheses, low-capital validation experiments, cash/runway sensitivities, conditional 3/6/12/24-month horizons and stop criteria. No owner-approved spending, partner, release or implementation decision.

- [PQ sponsorship, grant qualification and procurement evidence (11 Dec 2026)](PQ_SPONSORSHIP_AND_GRANT_QUALIFICATION_2026-12-11.md) — fresh market changes, research-grant precedent, primary-source eligibility, sponsorship rules and paid qualification hypotheses. No applications, client commitments or protocol changes.

- [Native payment adoption and independent merchant economics (11 Dec 2026)](NATIVE_PAYMENT_ADOPTION_AND_MERCHANT_ECONOMICS_2026-12-11.md) — payment-market primary data, independent gateway precedents, merchant settlement preference, fee/subscription economics, PQ invoice and recovery boundaries, evidence-led adoption. No merchant, integration or production payment established.

- [Independent exchange build-versus-integrate (11 Dec 2026)](INDEPENDENT_EXCHANGE_BUILD_VERSUS_INTEGRATE_2026-12-11.md) — pinned source maintenance/license screen, hosted vendor limitations, custody and PQ settlement boundaries, conditional operator break-even and venue route selection. No deployment, vendor quote or operator commitment.

- [First capital and investor qualification (11 Dec 2026)](FIRST_CAPITAL_AND_INVESTOR_QUALIFICATION_2026-12-11.md) — regional investor mandates and actual check ranges, accelerator token-rights compatibility, funding concentration and $1k/$10k/$100k conditional capital ladder. No outreach, funding or agreement.

- [Early user growth and market quality (11 Dec 2026)](EARLY_USER_GROWTH_AND_MARKET_QUALITY_2026-12-11.md) — contemporary PQ competitor metrics, cohort conversion/support sensitivity, eligible swap receipts, independent liquidity economics and market-integrity boundaries. No user count, market or actual growth established.

## Strategic research — token compatibility and PQ upgrade timing

**Owner update, 13 December 2026:** bounded signed native payload is now selected
for the pre-public B candidate; the [Core increment](../execution/CORE_FOUNDATION.md#owner-approved-payload-increment--13-december-2026)
and [MVP](../QASPA_MVP.md) own implementation and archive-retention requirements.
The report below retains its inspected baseline; only carrier deferral is
superseded. Token engines, covenants and bridges remain separate deferred scope.

- [Tokens, Kaspa ecosystem compatibility and PQ prelaunch timing (12 Dec 2026)](TOKEN_COMPATIBILITY_AND_PQ_PRELAUNCH_RESEARCH_2026-12-12.md) — pinned KRC20/KRC721/KCC20 source inventory and reuse licenses; current strict-PQ payload/script limits; existing V2 RPC surfaces; Testnet/Mainnet timing; first-A compatibility; optional existing-token migration and source/bridge PQ dependencies. **Recommendation: defer token runtime work unless it is a concrete launch requirement.** Payload fields already exist; later newly accepted payload/covenant semantics need a separately qualified consensus upgrade. No token-specific launch gate, copied native balances, new D/RQ item, implementation or bridge is approved.

## Strategic research - TypeScript wallet platform (19 Dec 2026)

Non-normative research evidence for the owner's TypeScript wallet direction. None of these reports creates a D-item, package, CI gate or implementation branch.

- **[TS wallet frontend and Rust handoff](QASPA_TS_WALLET_FRONTEND_RUST_HANDOFF_2026-12-20.md)** — owner decisions, open boundaries and links to the Devnet and UI evidence; historical source revisions and platform limitations remain explicit.
- **[Universal UI comparison and decision preparation](QASPA_TS_WALLET_UNIVERSAL_UI_DECISION_PREPARATION_2026-12-21.md)** — current Base UI, Ark UI/Zag, React Native Reusables and Tamagui evidence, SSR/CSP/accessibility experiments, support costs and open native checks. The owner has not selected a library.
- [Ark/Base UI, CSP and SSR comparison method](QASPA_TS_WALLET_ARK_BASE_CSP_SSR_METHOD_2026-12-21.md) — reproducible criteria and separation of observed runs from assumptions.
- [Rust napi/Electron Devnet spikes](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md) — isolated payment, dialog, preview, crash, injected storage error and reorg evidence; no claim of current-master or production qualification.
- [Universal UI historical analysis (21 Dec 2026)](QASPA_TS_WALLET_UNIVERSAL_UI_HISTORY_2026-12-21.md) — an independent Tamagui-first recommendation and its supporting experiments; preserve as a research perspective, not an owner decision. Compare with the current four-candidate report above.
- [TS wallet: recorded owner direction and findings summary (19 Dec 2026)](QASPA_TS_WALLET_DIRECTION_2026-12-19.md) - owner direction recorded as context, summary of the findings below and open questions for the owner.
- [T3 Code architecture and code sharing (19 Dec 2026)](QASPA_TS_WALLET_T3_CODE_ARCHITECTURE_2026-12-19.md) - how T3 Code and create-t3-turbo share code across web, mobile and desktop.
- [Cross-platform sharing for web, mobile and desktop (19 Dec 2026)](QASPA_TS_WALLET_CROSS_PLATFORM_SHARING_2026-12-19.md) - framework and real-team comparison; architecture options.
- [Wallet native capabilities and ports (19 Dec 2026)](QASPA_TS_WALLET_WALLET_NATIVE_PORTS_2026-12-19.md) - secure storage, presence, QR, clipboard and screen-guard ports per runtime.
- [Plugin slot order, typed registry and failure isolation (19 Dec 2026)](QASPA_TS_WALLET_PLUGIN_SLOT_ORDER_REGISTRY_ISOLATION_2026-12-19.md) - ordering, id and ref conventions and isolation options.
- [Styling stack for web, Expo/RN and Electron (19 Dec 2026)](QASPA_TS_WALLET_STYLING_STACK_2026-12-19.md) - token-first candidates and maturity.
- [Slot and extension-point DX at scale (19 Dec 2026)](QASPA_TS_WALLET_SLOT_DX_INDUSTRY_2026-12-19.md) - VS Code, Backstage, Grafana, Medusa and others.
- **[Start here for plugin implementation](QASPA_TS_WALLET_PLUGIN_IMPLEMENTATION_2026-12-20.md)** — scoped assignments, verified repository revisions, dependencies, acceptance checks and release boundaries. The earlier SPI handoff is historical.
- [Delivery order and review boundaries](QASPA_TS_WALLET_PLUGIN_DELIVERY_2026-12-20.md) — parallel assignments, prerequisites, evidence and handoff between repositories.
- [Plugin contracts and acceptance tests](QASPA_TS_WALLET_PLUGIN_ACCEPTANCE_2026-12-20.md) — proposed interfaces, owner selection, concurrency, access and recovery. Includes a [runnable TypeScript probe](fixtures/ts_wallet_plugin_contracts.mts).
- [TS wallet: plugin and slot SPI handoff (20 Dec 2026)](QASPA_TS_WALLET_PLUGIN_SPI_HANDOFF_2026-12-20.md) - what is decided, what is only proposed, ordering model, ids, failure isolation, next steps for another agent.
- [TS wallet plugin SPI review and reproducible probes (20 Dec 2026)](QASPA_TS_WALLET_PLUGIN_SPI_REVIEW_2026-12-20.md) - one authoring path, automatic placement and live changes to a collection. Includes a dependency survey, Node contract checks and a two-provider Chromium experiment with EF and LMU.
- [Single plugin API migration plan (20 Dec 2026)](QASPA_TS_WALLET_PLUGIN_EF_MIGRATION_PLAN_2026-12-20.md) - EF package migration, LMU restart and rollback, independent authors, release checks and scale tests across projects.
- [Plugins extending plugins (20 Dec 2026)](QASPA_TS_WALLET_PLUGIN_COMPOSITION_2026-12-20.md) - three independent authors, client and server contracts, eight published EF planner checks and a proposed release ownership check.
- [Plugin platform implementation plan (20 Dec 2026)](QASPA_TS_WALLET_PLUGIN_PLATFORM_PLAN_2026-12-20.md) - scope, release ownership, seven tasks for AI authors, estimates, consent and the first isolated server-side rule.
- [Guide to extensible modules and plugins (20 Dec 2026)](QASPA_TS_WALLET_PLUGIN_AUTHOR_GUIDE_2026-12-20.md) - practical author and owner workflow using shared extension contracts, examples and anti-patterns.
- [AI as an independent plugin author (20 Dec 2026)](QASPA_TS_WALLET_PLUGIN_AI_AUTHORING_PLAN_2026-12-20.md) - seven author tasks, architecture boundaries, owner APIs, budget and acceptance without product source access.
- [Plugin permissions across 17 platforms and execution environments (20 Dec 2026)](QASPA_TS_WALLET_PLUGIN_PERMISSIONS_2026-12-20.md) - Chrome, GitHub, Slack, Forge, Figma, Shopify, VS Code and ten further comparisons. Project implications for consent, data flow and permission changes.
- [Slots in other frameworks and ordering critique (20 Dec 2026)](QASPA_TS_WALLET_SLOTS_FRAMEWORKS_ORDERING_CRITIQUE_2026-12-20.md) - who decides order elsewhere, failure modes of our model, minimal model, open questions.
- [NitroUI and renderer alternatives (20 Dec 2026)](QASPA_TS_WALLET_NITROUI_AND_RENDERER_ALTERNATIVES_2026-12-20.md) - what NitroUI is and why RN plus Expo stays.
- [Critical view of T3 Code, Electron and RN-web (20 Dec 2026)](QASPA_TS_WALLET_CRITICAL_T3_ELECTRON_RNWEB_2026-12-20.md) - evidence on code sharing, Electron security, Bluesky as RN-web case.
- [Spike: ML-DSA signing in WASM (20 Dec 2026)](QASPA_TS_WALLET_SPIKE_WASM_PQ_SIGNING_2026-12-20.md) - sizes and timings, platform gate observation.
- [Mobile signing bridge and platform gate (20 Dec 2026)](QASPA_TS_WALLET_MOBILE_SIGNING_BRIDGE_2026-12-20.md) - Hermes and Wasm, UniFFI-RN versus alternatives, why require_signing_platform exists.
- [Spike: Rust FFI signing for Expo/RN (20 Dec 2026)](QASPA_TS_WALLET_SPIKE_FFI_SIGNING_2026-12-20.md) - builds, opaque handle, emulator results, go/no-go for device validation.
- [Spike: Expo, RN-web and Electron shell (20 Dec 2026)](QASPA_TS_WALLET_SPIKE_SHELL_EXPO_ELECTRON_2026-12-20.md) - routing under app://, vault bridge, a11y, iOS build blocker.
- [TS wallet: frontend stack proposal with open doubts (20 Dec 2026)](QASPA_TS_WALLET_FRONTEND_STACK_PROPOSAL_2026-12-20.md) - proposed platform stack, corrections after critique, unfiltered open questions.
- [TS wallet: independent critique of the stack proposal (20 Dec 2026)](QASPA_TS_WALLET_FRONTEND_STACK_CRITIQUE_2026-12-20.md) - 11 findings with evidence and per-point verdicts.
- [TS wallet: signing across platforms, options (20 Dec 2026)](QASPA_TS_WALLET_SIGNING_PLATFORM_OPTIONS_2026-12-20.md) - why the platform gate exists, what evidence each platform needs, four options and questions for D05.

## Current research register

| Area | Research IDs | Current state | Primary read |
|---|---|---|---|
| UTXO state commitment and full-L1 PQ claims | RQ-01, RQ-09 | Retained engineering evidence reproduced; no replacement selected or independent crypto audit. Generic quantum models retain explicit valid-state, coherent-memory and D07 assumptions. The original IBD uniqueness/store-integrity finding is remediated in merged #34; its tests do not prove accumulator PQ security. The 7 Dec 2026 PESS/modular-PESS preprint is now cross-referenced in the D19 addendum; it does not solve the fixed-header snapshot opening game. | [Decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md), [MuHash assurance research](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md) |
| Output/suite, script eligibility and proof-system safety | RQ-02, RQ-03, RQ-08, RQ-14 | Core #33 is merged; the PQ Payment v1 candidate spec/corpus are now in master. Exact public freeze, independent cryptographic review and release qualification remain. | [Critical source audit](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md), [deep trade-offs](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) |
| Wallet durability, recovery and key lifetime | RQ-06, RQ-13, RQ-15 | Wallet #37 is merged. The final `bf43457d` H4 receipt passed; prior temp-file ownership, watch identity, acceptance reconciliation and workflow coverage findings were addressed. Recovery follow-up #58 and the 1,024-key public lifetime policy remain separate. | [Wallet recovery/security](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md), [critical synthesis](CRITICAL_RESEARCH_SYNTHESIS_2026-12-08.md) |
| Wallet acceptance and intent binding | RQ-16, RQ-17 | Historical findings must be read with the merged Wallet #37 fixes and final H4 receipt. Full recovery and cross-component intent qualification remain bounded by the current execution plan. | [Wallet current addendum](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md), [historical uncertainty review](PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) |
| PQ resource economics and history completeness | RQ-07, RQ-10 | Partial measurements and sync evidence exist; final 10-BPS profile and explicit history guarantees remain. | [Consensus resource research](PQ_CONSENSUS_RESOURCE_UPGRADE_RESEARCH_2026-12-07.md) |
| Mining launch distribution, ASIC/hashpower concentration, pool architecture, miner incentives and PoW/pool attacks | **RQ-18A–J** | **Source collection v10 checked 8 Dec; no conclusion or design selected.** Adds direct FAW, propagation-delay FAW, EFAW/eclipse interaction and pool-retaliation studies to the 2026 miner fairness/churn, electricity-shock, Stratum Mining/JDP, reward-sharing, FWAP and timestamped kHeavyHash rental evidence. Qaspa blue/red/non-DAA reward and 1,000-DAA maturity audit is pinned to the 8 December source; merged #34 H3 evidence is recorded separately. No pool or launch mechanism is selected; the Poisson model is not a DAG reward forecast. | [RQ-18 mining/pool dossier](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md) |
| Public network bootstrap, peer diversity, propagation and routing resilience | **RQ-19A–F** | **Source collection v6 checked 9 Dec; no public network design selected.** Public Mainnet/Testnet profiles still inherit Kaspa genesis/seeds/network ID and have `pq_chain_id: None`, so public P0-03/G1 remains open. The controlled PQ devnet in merged Mining #34 has a bounded identity contract: Chain ID + genesis are encoded in the existing Version network string and mismatches are rejected. This is devnet-only source evidence, not public-network qualification or peer authentication. | [RQ-19 network bootstrap/routing dossier](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md), [critical synthesis](CRITICAL_RESEARCH_SYNTHESIS_2026-12-08.md) |
| Stage A receiving privacy and optional extensions | RQ-04, RQ-05, RQ-11, RQ-12 | Deferred/future; do not expand Stage B. | [First comparison](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md), [second comparison](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) |

RQ-18A–J is research under existing D07/D17/D18 and R19/R20. RQ-19A–F is research under existing D02/D13/D17 and R12/R19. Neither creates a new D-item, implementation package, pool/network implementation branch, consensus change or mandatory CI gate. Source collection is not an owner decision.

## Integrated critical research — current decision view

- [Critical research synthesis](CRITICAL_RESEARCH_SYNTHESIS_2026-12-08.md) integrates D19, ML-DSA assurance, wallet recovery, 10-BPS resource economics, mining/pools, network identity and Kaspa upstream maturity into one priority order. It preserves the existing RQ/D-item structure and makes no new implementation decision.
- [D19 and ML-DSA assurance checks](CRYPTO_ASSURANCE_CHECKS_2026-12-09.md) adds reproducible three-implementation payment-signature interoperability, 70 selected native NIST ML-DSA-44 cases, bounded C/Python MuHash conformance and explicit corrections to the nominal-supply/admissible-state assumptions. Functional results do not close side-channel review, entropy qualification, D19 cryptographic assurance or public deployment.
- [MuHash fixed-header / post-quantum opening research](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md) refines RQ-01: Shor does not trivially forge MuHash. The current 256-bit element-hash model gives ~2^97.35 idealized Grover queries under a nominal-supply substitution whose cumulative issuance/DAA premise is not yet proved, but assumes coherent membership lookup over a theoretical target set requiring ~90.8 EB of raw digests; this is not a physical attack estimate. The 7 Dec 2026 Baumann–Linnhoff-Popien PESS paper improves the abstract modular balance/collision subproblem after discrete logs: modular bounds are ~2^1106 with ordinary memory and ~2^845 with QRACM at q≈2^3072; polynomial-space modular PESS gives a sub-polynomial saving over Grover, while the paper's short-quantum-run result is for integer PESS, not a modular bound. QRACM (coherent reads of classical tables) and QRAQM (quantum-state memory) are distinct; Senge's concurrent 2^(3n/11) PESS claim uses QRAQM. None of these arbitrary subset-collision results establishes a fixed-target second-preimage or valid alternative UTXO snapshot. The IBD snapshot trust boundary and valid-record reduction still need independent review.

## Deep review — Kaspa PQ trajectory and unresolved Qaspa choices

- [RQ Deep Review](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md) covers Kaspa's KIP-16 Active opcode framework and the separate deprecation of its legacy RISC Zero STARK 0x21 verifier for new deployments, plus KIP-22 P2MR, KOC, signature families, UTXO commitment alternatives and adversarial test requirements. Official high-level docs and the merged verifier deprecation guidance are inconsistent; this discrepancy is recorded. Non-normative.
- **LtHash caution:** ePrint 2026/2083 reports ~2^81 queries for LtHash16 and a parameter-specific support requirement of at least 550^8 (~2^72.83) elements across two colliding sets. Substituting the nominal Qaspa/Kaspa schedule as a live-supply ceiling would give <2^62.30 combined nonzero UTXOs, a 10.53-bit arithmetic margin. The cumulative issuance/DAA proof and the transfer from states reachable through valid history to every opening admitted by the snapshot verifier are still missing; neither the nominal table sum nor D07 freeze alone establishes the exclusion claim. The [D19/ML-DSA assurance check](CRYPTO_ASSURANCE_CHECKS_2026-12-09.md) records these premises. The identical 426-entry monetary tables permit the same nominal calculation for both inspected Qaspa/Kaspa profiles, not the same proved supply theorem. Solana's [SIMD-0215](https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0215-accounts-lattice-hash.md) capitalization argument has its own assumptions; it does not establish Qaspa's bound. See [RQ Deep Review §2.12](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).
- **ML-DSA implementation assurance:** the Qaspa ordinary-payment path uses RustCrypto `ml-dsa 0.1.2`, hedged signing and explicit context; the crate's own README says it has never been independently audited. Three public upstream advisories (variable-time signing division, repeated hint-index malleability and the `r0 = 0` `use_hint` off-by-two) list fixes before 0.1.2; this is maintenance evidence, not an audit. FIPS 204 errata, finite rejection-loop behavior, side-channel review and platform qualification still need explicit closure. This lowers confidence in implementation assurance, not in ML-DSA as a standardized family. See [RQ Deep Review §5.1](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).
- **Falcon/FN-DSA maturity:** Kaspa's Falcon-512 verifier PR #761 is stale/incomplete, and NIST's FIPS 206 team proposed a revised fixed-point/KAT specification plan on 28 September 2026; FN-DSA is not yet a final standard. Do not count the branch as a production PQ verifier or assume its parameters/encoding are stable. See [RQ Deep Review §2.14](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md) and [NIST FIPS 206 team discussion](https://groups.google.com/a/list.nist.gov/g/pqc-forum/c/7z-y5qp-W2Y/m/hzMIayRCBQAJ).
- **Experimental LtHash candidate:** the DagKnight fork's `dk-lthash-shadow` branch is an unaudited devnet-only shadow, not a consensus replacement. It uses a custom Blake2b-512 → 2×ChaCha20 expansion (not Solana's BLAKE3 XOF), has promising single-machine CPU results but 5.33× serialized state size, and explicitly leaves Wagner, custom-expansion, SIS/BKZ, quantum k-tree and digest-width questions for cryptographic review. Under ideal generic models its 512-bit seed gives ~2^170.7 BHT chosen-collision queries (an enormous classical table requiring coherent lookup) and ~2^225.35 multi-target Grover second-preimage queries under the conditional nominal-supply target-count substitution; the 256-bit final digest is a separate whole-state game. The specific ePrint 2026/2083 550^8-support comparison still requires a proved cumulative live-supply bound and its applicability to the snapshot verifier's acceptance domain; neither premise is established here. See [RQ Deep Review §2.12a](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md) and the [D19/ML-DSA assurance check](CRYPTO_ASSURANCE_CHECKS_2026-12-09.md).
- **Non-Grover quantum mining proposals:** Park's 2025/2026 “Big Step” paper and Suh/Park's 2026 follow-up claim non-unitary one-step nonce search and Bitcoin extra-nonce/timestamp expansion. The non-unitary operation's physical implementation, postselection success probability and full expected-resource accounting are not yet independently reproduced; the Bitcoin search-space construction does not transfer directly to Qaspa's template-dependent kHeavyHash matrix. See [RQ Deep Review §2.11a](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).
- **kHeavyHash quantum-PoW nuance:** upstream Rusty Kaspa source shows the 64×64 rank-selected matrix is seeded only by the fixed pre-PoW hash, so a Grover oracle for a fixed template can precompute it classically; the forward hash evaluation contains both Keccak/cSHAKE permutations and the exact fixed-matrix integer transform; target comparison and inverse/uncomputation add further work. The source uses integer multiply/accumulate plus shift (not textbook GF(16) arithmetic), and rank selection uses floating-point elimination. The direct nonce domain for one fixed timestamp/template is only 2^64; extra work requires protocol-valid timestamp or template changes. No complete reversible gate/qubit/depth estimate is established in this dossier; see [RQ Deep Review §2.11](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).
- **Solana LtHash maturity update (9 Dec):** SIMD-0215 (bank/account-state LtHash), SIMD-0220 (snapshot hash derived from `accounts_lattice_hash.out()`) and SIMD-0223 (removal of the Merkle Accounts Delta Hash) are all marked Activated in the primary proposal repository. This is an integrated account-state/snapshot adoption, but it does not provide inclusion/exclusion proofs and does not settle Qaspa's UTXO/GHOSTDAG/reorg/IBD invariants. See [RQ Deep Review §2.5](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).

**Latest upstream status (9 Dec):** KIPs PR #50 remains open/Proposed with zero review submissions or PR discussion comments; P2MR PR #37 and separate P2SH/P2PKH Draft PR #48 are both unmerged and overlap in the KIP-22 label; rusty-kaspa PR #1186 is an open DAGKnight conflict-zone vote-state tree proposal, not a UTXO accumulator; PR #1192 is a Draft Schnorr SDK verification helper, not PQ; Falcon PR #761 remains an old Draft with TODO/disabled integration points and WASM dependency issues. The two key-hiding proposals reduce public-key exposure while outputs are unspent; neither supplies a PQ signature. See [RQ Deep Review §§2.14–2.15](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).
- **DAGKnight UMC distinction:** rusty-kaspa PR #1186 is a separate `dagknight`-branch proposal for a conflict-zone vote-state tree over block hashes/work scores, not a UTXO multiset commitment or PQ accumulator. See [RQ Deep Review §2.16](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).

## Critical upstream security update — RISC Zero / KIP-16

Kaspa's KIP-16 remains **Active** as a general ZK precompile framework, but the specific legacy RISC Zero STARK verifier tag `0x21` is marked deprecated/unsound for new deployments by merged rusty-kaspa PR #1176. Merged rusty-kaspa PR #1176 preserves the legacy 4.0.4 circuit only for consensus compatibility and separately updates the RISC Zero Groth16 SDK to patched 3.1.0/3.0.6. Important distinction: GHSA's detailed claim-substitution flaw concerns RISC Zero's Groth16 wrapper/recursion path; PR #1176 independently labels the legacy STARK circuit unsound. Generic BN254 Groth16 tag `0x20` is active but not PQ-safe. Kaspa v2.1.0 includes merged PR #1176: it upgrades the Groth16 SDK to patched RISC Zero 3.1.0 / Groth16 3.0.6, while retaining the old unsound 0x21 verifier only for consensus compatibility. Do not treat legacy tag 0x21 as a recommended new-deployment verifier. The official high-level Toccata docs still list it as a PQ STARK mode, so this is a documentation inconsistency that should be resolved with maintainers. See [deep review §2.7](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md). The older RQ-14 row below refers to historical source discovery; its current status is superseded by this correction.

## Proof-of-work quantum risk

RQ Deep Review §2.11 separates quantum mining/Grover search from Shor attacks on signatures and hash-collision security. PRX Quantum 2026 argues Grover mining is not practically relevant for Bitcoin SHA-256 under its modeled assumptions (error-correction overhead and poor parallelism); it is not a kHeavyHash/GHOSTDAG estimate. Qaspa needs a matching reversible-circuit cost model and GHOSTDAG/DAA accepted-reward simulation before making a chain-specific claim. No PoW change is recommended; keep this as Mainnet research/monitoring, not an MVP feature.

## Hash security follow-up

Do not select a state-commitment digest by output length alone. NIST IR 8547 distinguishes collision and preimage strength; IETF RFC 9958 separates the quantum threat to public-key schemes from hash primitives; the BLAKE3 specification targets 128-bit security for all stated goals despite its 256-bit default output. The exact hash-queue commitment game and digest composition need independent review before parameters are frozen. See [RQ Deep Review §2.9](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).

### Read the existing uncertainty and implementation evidence alongside RQ Deep Review

The new upstream comparison is a synthesis, not a replacement for the deeper Qaspa-specific experiments. Read these together:
- [Primary-source assurance audit](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md) — MuHash theorem assumptions vs fixed-header valid-UTXO opening, ML-DSA entropy/commitment games and exact trust boundary.
- [Uncertainty/assurance regression](PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) — RQ-16 wallet Accepted-state counterexample and exact selected-chain negative tests.
- [Controlled UTXO commitment spikes](UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md) — history-dependent queue roots, smallest consensus-divergence fixtures, cached Merkle comparison and limitations of toy durability tests.
- [Kaspa ↔ Qaspa deep trade-offs](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) — exact full-spend cost, 32-byte commitment attack games, random vs deterministic wallet keys, and the distinction between signature, state and economic reorg security.
- [RQ-18 mining/pool dossier](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md) — source collection v10; FAW/FWAP/eclipsing, miner ownership vs pool share, and Qaspa-native DAG reward simulation gaps.
- [RQ-19 network resilience dossier](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md) — identity/bootstrap, ASN diversity, eclipse/BGP and routing resilience.

**Priority rule:** do not repeat source collection where the register already has a current dossier. Spend new effort on a falsifiable missing proof or Qaspa-specific measurement: D19 fixed-header UTXO opening, D07 supply-bound support count, D17 GHOSTDAG/DAA reward/attack simulation, and RQ-16 real Wallet/selected-chain E2E. The research set is broad; the highest uncertainty is now in these concrete proof obligations, not in accumulating more generic PQ articles.

## BN254 / proof-system caution

The Ethereum Foundation's 6 Dec 2026 warning says BN254 should be treated as insecure even against classical attackers in systems relying on it. This is distinct from Shor's quantum threat and from the RISC Zero GHSA / Kaspa legacy STARK deprecation. Qaspa has no BN254 proof-verifier requirement in Stage B; do not add ZK or import BN254 based on upstream precedent. See [RQ Deep Review](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).

## Cross-chain PQ migration comparison

The deep review now compares Kaspa with Bitcoin BIP-360/BIP-361 (draft output/migration proposals) and Ethereum's leanXMSS/leanVM, account abstraction and hash-based commitment roadmap. Use these as comparative design evidence, not as Qaspa decisions. Bitcoin's P2MR mitigates long-exposure key risk but is not a PQ signature; Ethereum's hash-based validator signatures introduce state/aggregation costs; Kaspa's legacy native STARK 0x21 verifier is deprecated for new deployments, although KIP-16 remains Active as a broader opcode framework. See [RQ Deep Review §2.10](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).

## Ethereum roadmap timing caution

Ethereum's end-2027 PQ goal is not the same as full L* readiness: the EF September 2026 priorities snapshot describes J* as temporary reduced-guarantee MV-PQ and L* as full readiness later in the Strawmap. Treat both as planning horizons, not guaranteed fork dates. See [RQ Deep Review §2.10](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).

## Kaspa P2MR / quantum-exposure proposal

Open Kaspa KIPs [PR #37 (KIP-22 P2MR)](https://github.com/kaspanet/kips/pull/37) proposes hiding public keys behind a Merkle root and removing the key-path spend. Treat it as **long-exposure mitigation**, not a PQ signature: a classical signature leaf still exposes its public key when spent. The companion [Falcon-512 verifier PR #761](https://github.com/kaspanet/rusty-kaspa/pull/761) remains Draft and stale with a WASM dependency/build issue. See [RQ Deep Review §2.13](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md) for wallet/KIP-5, KIP-10 mass, KIP-17 asset and propagation/DoS trade-offs.

## Latest Kaspa upstream signal — proposed epoch-bound LtHash PR #50

Kaspa KIPs PR [#50](https://github.com/kaspanet/kips/pull/50) is open (not merged); its proposed KIP-XXXX combines pruning-point epoch remapping, a 64-bit element-count binding and DAG-derived domain entropy for LtHash. It is a research signal, not an adopted Qaspa/Kaspa consensus rule. The deep review §2.12 records the attack assumptions that still need proof: entropy bias/grinding, predictability before epoch rotation, deterministic remap/IBD/reorg behavior, and the limited scope of count binding. Do not infer that count binding solves equal-cardinality lattice collisions or that a public mergeset is an unpredictable randomness beacon.

## How agents should use this library

**Authority and evidence states**

- **ACCEPTED** — owner-approved product direction; follow the normative MVP/Decision Register.
- **CANDIDATE** — implementation or spec exists, but it is not automatically a frozen public contract or a release PASS.
- **RESEARCH** — source collection or analysis only; it does not authorize implementation, new consensus bytes or a new gate.
- **QUALIFICATION** — exact-head test/measurement/review evidence; name the repository, SHA, command/workflow, environment and artifact.
- **HISTORICAL** — retained for provenance; never copy its old queued/failed/status statements as current.

**Source types**

- **Primary code/specification:** source repository, protocol spec, RFC, standard or exact implementation.
- **Peer-reviewed research:** paper with publication venue/date; record the model, data window and assumptions.
- **Operator/vendor data:** marketplace, pool operator, manufacturer or service-reported values; preserve retrieval time and coverage.
- **Aggregator/secondary data:** discovery only until cross-checked; never treat a dashboard as a complete ownership census.
- **Experiment/model:** label synthetic, native, testnet or production evidence separately; record reproducible commands and raw artifacts.

**Required source record:** exact URL and revision/date; the narrow claim supported; evidence type; what the source does *not* establish; Qaspa relevance; and the next measurement/test that could change the status. Normalize URLs without fragments for source counts, but retain section anchors in the dossier. Do not silently merge incompatible snapshots.

**Do not duplicate lanes or promote research into scope.** RQ-18A/B already cover the user's early-hashrate/fair-launch concern; RQ-18C/D/I cover pool template authority, accounting and payout; RQ-18E/H cover 51%/reorg/withholding; RQ-18F/G/J cover measurement, security budget and reward variance. RQ-19A–F cover bootstrap, identity, topology, propagation and routing. No new RQ-20 is needed for these concerns. Research may map to an existing D-item/package/gate; it does not create another one.

## Current parallel research lanes

| Lane | Existing IDs | Evidence to collect next | Boundary |
|---|---|---|---|
| Early launch and physical hashpower | RQ-18A/B | Public-start timing, hardware lead times, kHeavyHash fleet/rental snapshots, power/hosting concentration, sudden large-farm entry and small-miner access. | No equal-hash promise, whitelist, slow-start or PoW change is approved. |
| Pool control and payout fairness | RQ-18C/D/I | Separate template authority, share validation, custody, payout formula, pool failover and DAG-aware accepted coinbase accounting; compare SV2/JDP, DATUM, P2Poolv2 and Braidpool. | No pool/sharechain implementation or payout model is selected. |
| Attack and security economics | RQ-18E/H | Map selfish mining, FAW/FWAP, block withholding, pool collusion, rented hash and DAA manipulation to Qaspa's exact GHOSTDAG/DAA assumptions. | Do not import Bitcoin percentages or thresholds as Qaspa limits. |
| Measurement and reward variance | RQ-18F/G/J | Preserve time-aligned hashrate/pool/rental observations; build the native blue/red/mergeset/maturity reward-variance model. | Existing Poisson model is a baseline only, not a spendable-reward forecast. |
| Public network identity and bootstrap | RQ-19A/F | Fresh Qaspa identity/seed source evidence; P2P/RPC/address/signing chain binding; negative Qaspa↔Kaspa tests. | P0-03/G1 owns implementation; research does not select wire bytes. |
| Topology, propagation and routing | RQ-19B–E | Independent operators/ASNs/hosting, peer provenance, propagation p50/p95/p99, eclipse/BGP and outage observations. | Public Testnet measurements are required; local loopback E2E is not a substitute. |

These lanes can collect sources in parallel. Publish source-backed observations first; defer ranking, recommendations and owner decisions until the evidence sets are complete enough to compare.


## RQ register — concise status for agents

| ID | Question | Status / decision boundary |
|---|---|---|
| RQ-01 | UTXO state/snapshot commitment | Engineering evidence package complete; owner choice and independent crypto review open. |
| RQ-02 | Output commitment size and ML-DSA suite/security target | Core #33 is merged; ML-DSA-44/PQ Payment v1 is the current master candidate. Final public bytes/security target and independent review remain. |
| RQ-03 | Legacy #19 vs current #33 monetary/script format | Use the merged Core #33 B candidate now in master; PR #19 is a deferred Stage A proposal, not the current B format. |
| RQ-04 | Stable public receive / reusable address | Stage A/future; no B dependency. |
| RQ-05 | Fee sponsorship and signing intent | Future; keep current full-context signed transaction and retry semantics. |
| RQ-06 | Key durability, backup coverage and retries | W1/W2/H4 evidence exists; final exact-head qualification and public backup contract remain. |
| RQ-07 | PQ mass, fees and sustainable throughput | D18 release profile and real 10-BPS measurements remain. |
| RQ-08 | Legacy transaction/script paths that could bypass PQ-only spending | Actual consensus fail-closed boundary and negative corpus remain a B consumer gate. |
| RQ-09 | Full-L1 PQ claim inventory | Pre-public security-claim review; distinguish signatures, state commitment, PoW, trust roots and transport. |
| RQ-10 | Snapshot, pruning, scan and spent-history completeness | IBD evidence exists; define exact archive/pruned-node and wallet-history guarantees. |
| RQ-11 | Receiver privacy and metadata leakage | Stage A; no B unlinkability claim. |
| RQ-12 | ZK and future proof-system lanes | Exploratory/future; no new verifier or VM in B. |
| RQ-13 | Random backed batches vs deterministic key derivation | Decide before final public backup format; do not silently change the current covered-batch design. |
| RQ-14 | Alternative signatures, scripts and ZK verification | Research only; direct ML-DSA remains the B candidate. Kaspa's legacy native STARK 0x21 verifier is deprecated for new deployments; generic BN254 Groth16 0x20 is independent of the RISC Zero advisory and is not PQ-safe, with a separate classical warning. |
| RQ-15 | Wallet key-inventory lifetime | Current cap is 1,024; bound the public profile or qualify lossless expansion/rollover before a lifetime promise. |
| RQ-16 | Wallet false Accepted inference for conflicting transactions | Historical source finding addressed in merged #37; current recovery acceptance and exact integrated-source evidence remain separate. |
| RQ-17 | Final signed transaction vs user-confirmed intent | Verify the final C-signed bytes are bound to W's durable intent before broadcast; caller contract remains to qualify. |
| **RQ-18A/B** | **Fair launch, early hashpower distribution, ASIC/rental supply and power/hosting concentration** | **Source collection v10.** Adds longitudinal miner fairness/churn, 2026 electricity-shock evidence and a timestamped kHeavyHash rental snapshot. No launch schedule, cap or PoW change selected. |
| **RQ-18C/D/I** | **Pool template authority, share validation, payout fairness/custody and DAG-aware accounting** | **Source collection v10.** Adds Stratum V2 Mining/JDP distinction, formal absolute/relative reward-sharing criteria, decentralized reward-sharing research and Qaspa blue/red/non-DAA coinbase/maturity audit. No pool or payout design selected. |
| **RQ-18E/H** | **51%/reorg economics, selfish mining, DAA manipulation, FAW/FWAP and pool attacks** | **Source collection v10.** Adds pool protection-racket/withholding literature and 2026 miner/electricity concentration evidence. Qaspa-specific DAA/GHOSTDAG simulation remains open. |
| **RQ-18F/G/J** | **Monitoring, security budget and solo reward variance** | Existing first-order Poisson model is explicitly a block-count baseline only. Native blue/red/mergeset/maturity reward-variance simulation and time-aligned market series remain required before D17/G9 decisions. |
| **RQ-18J** | **Solo-mining reward variance versus pool smoothing at Qaspa block rate** | First-order Poisson block-count model added for a conditional 10-BPS baseline. It is explicitly not an actual GHOSTDAG reward model; native blue/red/mergeset/maturity simulation remains required before D17 decisions. |
| **RQ-19A/F** | **Bootstrap, immutable Chain ID and cross-network isolation** | **Source collection v6.** Public Mainnet/Testnet profiles retain inherited genesis/seeds and no PQ Chain ID. The controlled PQ devnet binds Chain ID + genesis into the Version network string; see the current RQ-19 addendum. No public wire format is selected by this research. |
| **RQ-19B–E** | **Peer/operator/ASN diversity, GHOSTDAG propagation, eclipse/BGP and public operations** | **Source collection v6.** Comparative Ethereum/Bitcoin primary specs are recorded; Qaspa public Testnet operator/ASN/propagation evidence is still absent. No seed/peer architecture selected. |

## RQ-01 — current decision-facing evidence

**Use these as the current summary, not the old experiment status lines below:**

- [UTXO commitment decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md) — overall recommendation, threat model, RQ-01 evidence and F1–F10 remaining scope.
- [Completed RocksDB and P2P transport results](UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md) — 15/15 matched RocksDB rows, 12 process-exit controls, actual three-node pruned IBD and live relay.
- [Queue identity and conditional bound](UTXO_COMMITMENT_QUEUE_IDENTITY_AND_STORAGE_2026-12-07.md) — full-record uniqueness, DAA premise and queue-size analysis.
- [Exact native DAG/DAA reacceptance and fresh opening](fixtures/README.md) — original native trace, cross-branch same-outpoint/different-DAA witness, independent MuHash replay, 93 fresh openings, 30 continuations and 217 rejected corrupt openings.
- [Reproducible fixtures](fixtures/README.md) — scripts, exact artifacts, commands and scope limits.

**Current conclusion boundary:** Hash-queue is a leading hash-based research candidate, not an approved or integrated consensus. The measured RocksDB pilot favours existing MuHash for storage/update cost. The new RQ-01 report separates the fixed-header multi-target second-preimage game from a chosen-record collision game that may be cheaper in abstract query complexity but has not been reduced to valid Qaspa outputs and a fixed accepted state. The hash-queue proposal's 384-bit record/link hashes may improve the per-record margin, but its 256-bit outer root also has a chosen-pair collision game, and its history/journal invariants remain unproven. These are generic quantum query models and source-level import findings, not reproduced exploits. Full-state PQ claims still require an owner decision, independent qualified cryptographic review and exact production qualification.

## Research by subject

### Consensus, signatures and security

- [Kaspa ↔ Qaspa first comparison, RQ-01–RQ-12](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) — source map and original option space.
- [Deep trade-offs, RQ-13/RQ-14](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) — NIST profiles, signature alternatives, output/state security and wallet derivation.
- [Critical primary-source assurance audit](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md) — MuHash theorem assumptions, fixed-root threat game, NIST/RFC boundaries and wallet secret lifecycle.
- [Uncertainty-first adversarial audit](PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) — RQ-16/RQ-17 source-level counterexamples and exact missing native tests.
- [Consensus resource/upgrade research](PQ_CONSENSUS_RESOURCE_UPGRADE_RESEARCH_2026-12-07.md) — mass, transport, KIP/version and proof-system source review.

### Wallet and recovery

- [Wallet recovery/crypto security](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md) — covered batches, backup/restore, derivation options, 1,024-key inventory and security assumptions.
- [Uncertainty/assurance regression](PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) — false Accepted inference and exact-intent review question.
- [Fixture index](fixtures/README.md) — wallet acceptance counterexample and reproducible source-level checks.

### Mining, launch and economics

- [Node and miner hosting price/policy snapshot (20 Dec 2026)](NODE_AND_MINER_HOSTING_2026-12-20.md) — VPS and dedicated candidates, ASIC purchase/rental, provider restrictions, example test budget and explicit compatibility/launch limits. Vendor prices and policies require rechecking; no deployment decision.
- [RQ-18 mining launch distribution and pool source collection v10](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md) — fair launch, ASIC supply, rented hash, pool architecture, production/prototype case studies, Qaspa blue/red/non-DAA reward semantics, DAA maturity, miner incentives, security budget, attack literature and conditional solo-variance model.
- [Cross-component impact and handoffs](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) — D07/D17/D18 timing and C/W/N/S ownership.
- [Phase 2 mining/network implementation](../phases/PHASE_2_MINING_NETWORK.md) — existing accepted solo/ASIC/reward scope.

### Network bootstrap and routing resilience

- [RQ-19 network bootstrap/routing source collection v6](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md) — DNS seed/peer discovery, Qaspa's inherited network identity/bootstrap source audit, layered network identity/transport/address types, ASN-aware peer grouping, eclipse/BGP/routing attacks and Testnet/Mainnet evidence needs.

### Wallet clients and shared SDK

- [Flutter readiness and TypeScript client comparison, 11 December](QASPA_WALLET_CLIENT_OPTIONS_2026-12-11.md) — current source inventory, readiness by direction, reusable Rust API/platform foundation, shared UI limits and matched substantive LOC estimates. Wallet remains separate from operator delivery; this is not approval to replace Flutter or a second wallet implementation plan.

### Operator onboarding and release experience

- [Executable operator Goal for the teammate](../execution/OPERATOR_ONBOARDING_GOAL.md) — owner-requested node/ASIC implementation with exact first-access/role payload, one Bridge node/config writer, cold-start bootstrap, interruption/concurrency recovery, installed E2E, separate software/human/deferred hardware status, Claude Code roles and resumable receipts. Wallet is separate; the existing plan remains the estimate source.
- [Bounded operator agent handoff](QASPA_OPERATOR_AGENT_HANDOFF_2026-12-11.md) — implementation intake, exact source/artifact handoffs, one writer and shared operation contract, dependency order, bounded outputs and verification; no scope or estimate expansion.
- [Web-first delivery and reuse plan](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md) — owner priority: browser setup and real management, console recovery, stock host-console reuse, existing Bridge, isolated CI/teammate E2E without a personal Linux PC, shared-wallet boundary and one nonduplicated implementation estimate.
- [Operator onboarding decision study, updated 11 December](QASPA_OPERATOR_ONBOARDING_STACK_2026-12-10.md) — roles, runtime alternatives, storage-aware updates, honest status and hardware qualification; current scope follows the web-first plan.
- [Evidence and proposed experiments](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md) — source ledger, external reuse boundaries, exact execution receipts, CI isolation and actual Flutter/SDK/platform gaps; missing installed-web/device/user observations remain under existing acceptance.
- [Historical research rounds](QASPA_OPERATOR_ONBOARDING_HISTORY_2026-12-10.md) — preserved original observations; superseded present-tense claims are not current readiness evidence.

This records the owner's interface priority and research within existing release/operator scope. It is not a new protocol, RQ, CI gate, implemented installer or public launch authorization.

### Process and branch integrity

- [Branch plan integrity](BRANCH_PLAN_INTEGRITY_2026-12-07.md) — branch-local plan preservation and agent handoffs.
- [Fixtures and source provenance](fixtures/README.md) — reproducibility requirements and limitations.

## Source coverage snapshot — 8 December 2026

- **RQ-18:** 100 unique URL targets after removing fragment-only differences, across peer-reviewed/abstract-level studies, protocol specifications, Qaspa consensus source, pool implementations, manufacturers and timestamped operator/marketplace data.
- **RQ-19:** 34 unique URL targets after removing fragment-only differences, across peer-reviewed network/routing research, primary P2P/address/ASMap specifications and code, current Qaspa master and active Stage B candidate source snapshots.
- **Combined:** 125 unique URL targets after cross-dossier de-duplication and fragment normalization. This is a source count, not a quality score or proof of completeness. Source quality and coverage limits are recorded separately; a dynamic operator/aggregator snapshot is not a network-wide census.

## Next research passes — parallel source collection, no new implementation scope

The following are research work lanes, not implementation assignments or owner decisions. Agents can collect sources in parallel; each lane must preserve provenance and limitations.

1. **RQ-18A/B — early launch and hashpower access.** Expand public-start timing, hardware lead times, compatible kHeavyHash fleet/rental availability, power/hosting concentration, sudden large-farm entry and small-miner access. Capture synchronized dated snapshots from manufacturers, marketplaces and operators. Separate no-premine, same public start, equal hardware access and equal coin distribution; they are not the same claim.
2. **RQ-18C/D/I — pools and reward distribution.** Compare template authority, share validation, payout formula, custody, operator failover and public verification. Keep Stratum Mining, Stratum V2 Job Declaration, DATUM, P2Poolv2 and Braidpool as distinct mechanisms. Map every payout model to actual Qaspa accepted blue/red/non-DAA coinbase outputs, DAA maturity and reorgs.
3. **RQ-18E/H — 51% and pool attacks.** Collect selfish-mining, FAW/FWAP, block-withholding, pool-hopping, rented-hash and DAA manipulation research. Translate each paper's assumptions into a question for Qaspa's exact GHOSTDAG/DAA parameters; do not import Bitcoin thresholds or quote attack percentages as Qaspa estimates.
4. **RQ-18F/G/J — measurement, security budget and reward variance.** Define a time-series schema for network/pool/operator-attributed hashrate, unknown share, stale blocks, reorgs, energy/hosting and rental availability. Replace the Poisson block-count baseline with a Qaspa-native blue/red/mergeset/maturity reward-variance model before any D17/G9 decision.
5. **RQ-19A/F — identity and bootstrap.** Keep the current source audit current as candidate heads change; collect primary references for seed discovery, identity binding and wrong-network rejection. Implementation remains P0-03/P2-01, not a new discovery service.
6. **RQ-19B–E — topology, propagation and routing.** Gather independent operator/ASN/hosting/region evidence, peer provenance, propagation distributions, eclipse/BGP and correlated-outage cases. Public Testnet measurements will be needed; loopback E2E is not a substitute.

**No new RQ-20 is required:** the user's early-miner-capture, pool-dominance, reward fairness and 51%-attack concerns are already covered by RQ-18A–J; bootstrap and network independence are covered by RQ-19A–F. Keep those subquestions explicit inside the existing lanes instead of duplicating the register.

After source collection, prepare a comparison with evidence strength, assumptions, unresolved questions and what would change an existing D07/D17/D18 decision. Do not rank or recommend a design until the source sets and Qaspa-specific measurements are adequate.

Not in this research pass: a new PoW/GPU algorithm, slow-start, whitelist/identity-gated mining, a pool/sharechain implementation, exchange listings, price targets, or Stage A privacy work. These remain outside accepted Stage B scope unless a separate owner decision changes it.

## Historical RQ-01 experiment archive — keep, but do not use old status as current status

These reports preserve original methods, results and failed runs. They are not deleted because their provenance is useful. Their old queued/failed/not-run statements are historical and have been superseded by the current decision evidence and storage/transport report.

| Historical report | How to use it now |
|---|---|
| [Native E2E results](UTXO_COMMITMENT_NATIVE_E2E_RESULTS_2026-12-07.md) | Original DAG/receiver/Rust evidence; its first P2P failure and pending retest are superseded by the later successful transport run. |
| [ARM64/IBD progress](UTXO_COMMITMENT_ARCH_IBD_PROGRESS_2026-12-07.md) | Original cross-architecture and failed-IBD diagnostic; final IBD status is in Storage/Transport Results. |
| [Native results / IBD epoch](UTXO_COMMITMENT_NATIVE_RESULTS_IBD_EPOCH_2026-12-07.md) | Earlier baseline; later native RocksDB, cross-architecture and real P2P evidence supersede its pending states. |
| [Native snapshot comparison](UTXO_COMMITMENT_NATIVE_SNAPSHOT_2026-12-07.md) | Earlier C++/synthetic snapshot work; useful methodology, not the final Rust/RocksDB decision. |
| [Three-way synthetic spikes](UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md) | Early in-memory Python/SQLite experiment; use matched Rust and RocksDB results for current performance discussion. |
| [Parallel/native comparison](UTXO_COMMITMENT_PARALLEL_AND_NATIVE_COMPARISON_2026-12-07.md) | Earlier in-memory native comparison; later ARM64 and durable storage results supersede its performance conclusion. |
| [MuHash recovery baseline](UTXO_COMMITMENT_MUHASH_RECOVERY_2026-12-07.md) | SQLite/process-exit model; use native RocksDB results for current storage evidence. |
| [DAG/trie decision study](UTXO_COMMITMENT_DAG_TRIE_DECISION_2026-12-07.md) | Original architecture matrix and toy studies; use the latest decision evidence for current trade-offs. |
| [Native DAG trace harness](UTXO_COMMITMENT_NATIVE_DAG_TRACE_2026-12-07.md) | Base accepted-diff harness; cross-branch DAA reacceptance is added in the final decision-evidence artifact. |
| [Security research](UTXO_COMMITMENT_SECURITY_RESEARCH_2026-12-07.md) | Initial threat study; use the later primary-source assurance audit and decision evidence for current security wording. |
| [Retention/checkpoint models](UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md) | Still useful as a model only; no production retention/GC policy has been selected. |
| [Streaming IBD model](UTXO_COMMITMENT_STREAMING_IBD_2026-12-07.md) | Still useful as a verifier model only; not candidate production wire or network IBD. |
| [Receiver integrity study](UTXO_COMMITMENT_RECEIVER_INTEGRITY_2026-12-07.md) | Source audit and native receiver controls; not an independent cryptographic audit. |

## Rules for agents and future research

- The normative MVP, Decision Register, Phase plans and readiness checklist outrank every research report.
- Read [STATUS.md](../STATUS.md) for exact current PR heads and checks before using any implementation result; a branch name or older SHA is not a current result.
- Every new source entry must state exact URL/revision/date, evidence type, the narrow claim supported, limits, Qaspa relevance and the next measurement/test.
- Keep peer-reviewed results, primary specs/code, vendor/operator data, aggregators, synthetic models, native tests and independent reviews separately labelled.
- Preserve raw timestamped snapshots and coverage. A rental listing is not guaranteed attack capacity; a pool dashboard is not an ownership census; unattributed hashrate remains unknown.
- Normalize URLs without fragments for counts, but preserve section anchors for precise citations. Do not combine incompatible timestamps or overwrite historical observations.
- A green experiment is not a production implementation, a full-L1 PQ proof or a public-network qualification.
- Do not create new D-items, packages, protocol bytes, CI gates or pool/network infrastructure merely because a research question exists. Map evidence to existing D07/D17/D18, P2 packages and G9.
- Do not turn research into a preferred design until the owner asks for a comparison/recommendation; record counterevidence and unknowns as carefully as supporting evidence.
- Keep upstream provenance as read-only links/SHAs; per AGENTS.md, do not publish Qaspa issues/PRs/comments upstream.

