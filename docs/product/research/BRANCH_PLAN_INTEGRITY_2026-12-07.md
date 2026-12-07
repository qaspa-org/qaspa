# Qaspa branch/PR plan integrity — research distribution and non-blocking handoffs

> **Historical snapshot (8 Dec 2026):** the branch SHAs and cross-branch status below describe the 7 December capture. Use [current STATUS.md](../STATUS.md) for live PR heads/checks and [LAUNCH_READINESS_CHECKLIST.md](../LAUNCH_READINESS_CHECKLIST.md) for current release readiness. The ownership and plan-preservation rules remain useful; do not treat old branch state as current.

**Inspected on 7 December 2026.** This is an **audit snapshot**, not a command to merge branches, replace owner docs, introduce new consensus rules or count queued tests as PASS. Preserve Stage B PQ transparent money first, then Stage A one-time invoices on unchanged released B verification/relay. Exactly the existing 49 product packages and H0–H7 handoffs remain authoritative.

**Live-reference disclaimer:** branches move continually. Latest inspected examples: master `8980a0ff`, Sync #29 `76dcba10`, Core #33 `535dcc93`, Mining #34 `325c3476`, Services #35 `7064fe26`, Wallet #37 `d08dd9df` (all partial display, 7 Dec). Do not execute a merge or acceptance judgment from these historical checkpoints. Recheck actual GitHub heads, parent ancestry, source and checks.

## 1. Verified existing document synchronization

The prior three research documents were **present with the same exact blob SHA** in all six inspected branches (`master`, `sync/rusty-kaspa-integration`, `mvp/core`, `mvp/mining-network`, `mvp/services`, `mvp/wallet-storage`):

| Document | Exact shared blob at inspection |
|---|---|
| [First PQ design comparison](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) | `f218be2c5096bd7eee2d0e26d7168c9f1e15f8ce` |
| [Deeper comparisons](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) | `bf01e219bfc10743b5e1557ea917041cae422f0d` |
| [RQ-01–RQ-14 impact/timing](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) | `cec1e20e94400ed1d833f3649c96e1ec5264fe0f` |

**Branch-specific plan differences are expected and must be preserved:** Sync has its own `DECISION_REGISTER`, `OPEN_DECISIONS`, qualification and Phase 0/1 source details; Core has `docs/product/execution/{CORE_FOUNDATION,WALLET,WALLET_GOAL,MINING_NETWORK,SERVICES_RELEASE,SERVICES_GOAL,README}.md`; Mining has an additional live `MINING_NETWORK_RECEIPT.md`; Wallet/Services have actual implementation-specific handoff details. **Do not overwrite one of these with a shorter master copy just to match SHA**. Product meanings and research can be identical while executors' current branch-local receipts legitimately differ.

Master deliberately owns the high-level product MVP and phases; its absence of branch-local execution files is not missing work. An active PR can consume a canonical source revision and still be incomplete on qualified E2E. Preserve `candidate / implemented / qualified / independently reviewed / released` as separate statuses.

## 2. Current stacked implementation architecture

| PR | Base / owner | Sources and evidence | Existing scope to keep moving |
|---|---|---|---|
| [Sync #29](https://github.com/qaspa-org/qaspa/pull/29) | master, selected upstream | PORT/ADAPT version/opcode, RPC, Node/SDK and dependency seam | No mandatory new hash-queue/LtHash/OTS import; RQ-08/14 are research/strict-B negative-test inputs |
| [Core #33](https://github.com/qaspa-org/qaspa/pull/33) | Sync, C | C-owned `PQ_PAYMENT_V1.md`, corpus, ML-DSA-44 output/signature/fee; transaction v0, ScriptPublicKey v1 | Keep one B money-byte authority and independent Core E2E; RQ-01 accumulator research separate from Core bounded acceptance |
| [Mining #34](https://github.com/qaspa-org/qaspa/pull/34) | Core, N | Node profile, software PoW, bridge, blue/red rewards, reorg, physical ASIC later | Covered real H3 requires W H2 payout, but independent software/bridge tests do not wait |
| [Services #35](https://github.com/qaspa-org/qaspa/pull/35) | Core, S | Accepted indexer→PostgreSQL→API/socket→Explorer, truthful history/reorg | Reported disposable-key Core-signed real money E2E ≠ W H4 backup/restore; S independent work continues |
| [Wallet #37](https://github.com/qaspa-org/qaspa/pull/37) | Core, W | Native W1 durable writer, encrypted typed payment inventory W2, later journal/restore | **Wallet PR exists**, superseding prior “no wallet owner” checkpoint. H2 real verified backup and H4 funded restore still require actual evidence |
| [Old invoice #19](https://github.com/qaspa-org/qaspa/pull/19) | master, research | Earlier Genesis one-time/37-byte v0 script PoC | Must not override accepted B-first/A-later or Core's v1/32-byte B output. Preserve PoC and mark old bytes historical |
| [Security #20](https://github.com/qaspa-org/qaspa/pull/20) | master, independent hardening | API/secret handling/E2E, some source overlapping with S | Integrate matching owned slices once, not a second Core/Services implementation |
| [Sync plan #18](https://github.com/qaspa-org/qaspa/pull/18) | master, docs | Original upstream planning | Read-only ancestor/source, #29 owns current selected integration |
| [CI #36](https://github.com/qaspa-org/qaspa/pull/36) | master, workflows | Cancel stale runs and deduplicate Actions triggers | No PQ research CI changes; avoid extra pushes only to regenerate a citation |

## 3. Research documents added in this pass

1. [Deep RQ-01 accumulator, snapshot and BlockDAG security](UTXO_COMMITMENT_SECURITY_RESEARCH_2026-12-07.md): exact MuHash pruning-import threat model, original Kaspa queue semantics, history-dependent root, signed event ordering, two state queues, rollback, crypto games, storage bound, alternatives and reproducible test matrix. **Critical for full-state PQ claim before public B**, not a requirement to implement hash queue in #33/#34.
2. [RQ-02/06/13 and new RQ-15 wallet crypto/recovery](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md): Pure ML-DSA full-message signing and hash-then-sign hazard; random covered keys vs hardened derivation proposals; W #37 implemented writer/inventory; exact backup vs pending journal; **current 1,024-key inventory cap** and sustainable public-wallet UX. **High capacity concern before public wallet product claim**, not a blocker for bounded H2.
3. [RQ-07/08/14 PQ resource and version upgrade](PQ_CONSENSUS_RESOURCE_UPGRADE_RESEARCH_2026-12-07.md): full input/output fee/mass, supported six-input bound, 10-BPS measurement requirements, Kaspa KIP-17/20/24/25 version differences, RISC Zero/BN254 safety and Stage A unchanged B binary compatibility.

These files are **research sources**, not new normative protocol specs. Specific LOC estimates remain in the earlier two comparison docs; alternative numerical rankings are intentionally not used to resolve unreviewed cryptographic choices.

## 4. Why documents are shared without forcing whole-branch sync

A master-to-child merge made solely for markdown can bring unrelated selected upstream, workflow, lockfile or code changes into an agent-owned draft and invalidate SHA-scoped CI/E2E. The safe visibility operation is:
- Recheck branch HEAD and existing research blob SHAs; **skip already-identical files**.
- Add missing **new** research files with one immutable blob each, without overwriting `DECISION_REGISTER`, `TEAM_EXECUTION`, Core corpus, Wallet W2, Mining receipt or Services SQL.
- Make **at most one** docs-only commit per relevant active branch, using nonforced expected-head update; if head advances, reconcile rather than clobber concurrent authors.
- **Do not** propagate full research trees into unrelated legacy #18/#19/#20 or CI #36 branches solely for identical history. Those have different bases/scopes; use canonical master links or review comments where needed.
- Do not claim docs-only pushes are free: workflow triggers may start CI, and queued checks still need genuine results. Avoid repetitive no-op updates or reruns for changing timestamps.
- After any parent merge, the integrator should compare actual changes and retain useful branch-specific execution evidence rather than blindly replacing its files.

## 5. Ownership and decision timing — what can safely continue

| Decision or gate | What is genuinely needed | Parallel work unaffected |
|---|---|---|
| **H1 candidate** | Core exact suite/Chain ID/commitment/output/signing context + shared corpus and accepted money-class negatives | RQ-01 root selection, future HD wallet, fee sponsors, ZK, A invoice delivery |
| **H2 Wallet** | Wallet W2 generated/reconstructed seed, atomic pre-exposure save and **verified independent** covering artifact; no issuance from a stale unknown state | H3 PoW prep, Services DB/index, root research |
| **H3 Mining** | Actual H2-backed payout, accepted reward outpoint and maturity, correct blue/red accounting | Physical ASIC result and full Wallet H4 are later separate gates |
| **H4 Wallet money** | Real core signer, covered payout, original signed bytes, clean restore/re-find/re-spend | Future HD/root/sponsor research |
| **H5 Services** | Same accepted outpoints/amounts and reorg checkpoint as node/W, lossless script/tx ID and truthful history coverage | Source-root crypto never independently validated in SQL |
| **Public B** | Owner public genesis, real release checks/ASIC/independent review, exact PQ security scope and RQ-01 state claim decision (new reviewed root or honest restricted claim) | Optional A public handle, ML-KEM, generic scripts/ZK and new suites |
| **Stage A** | Released B binaries/UTXOs/backups and wallet-only compatible private invoice lifecycle | No new consensus, Stratum job field, mandatory reindex or token swap |

**Special source-specific risks to preserve:**
- `PaymentKeyInventory` on W #37 has `MAX_BATCH_KEYS=64`, `MAX_INVENTORY_KEYS=1024`, spent/allocated keys retained. A safe bounded H2 is useful, but a **public unlimited-use wallet** cannot quietly stop issuing fresh addresses without a documented capacity/rollover plan. RQ-15 is high UX/availability research, **not** a W1/H2 stop.
- `txid` may identify the same monetary transaction for distinct hedged witness bytes; W original exact-byte journal and S canonical monetary deduplication are **different** responsibilities.
- Native Kaspa ZK `OpZkPrecompile` source availability isn't PQ safety; old RISC Zero native STARK remains unsound/deprecated, while BN254 is separately unsafe for PQ. C must not enable alternative spending authority by default.
- The same script/public commitment version and address bytes in B are also Stage A's receive-class contract. No competing #19 v0 PoC implementation may redefine them after release.
- A new state root algorithm may change header/pruning tests but should **not** require rewriting S monetary tables if canonical money/output facts are unchanged. Do not add speculative SQL root fields.

## 6. How to document an actual changed decision without new bureaucracy

Use the existing owning PR or protocol decision record, with: exact source SHA; current proposal and competing alternatives; criticality and **which safety property**; exact decision deadline (consumer, public wallet backup, public Genesis, later A or future); affected C/W/N/S modules and tests; invalidated evidence only; required reviewer; what work keeps going. No new project tracker or blanket CI gate is needed.

**Integrity conclusion:** the earlier research was already consistent across the six active stack branches. The new findings can be distributed as **shared immutable research documents** without editing live runtime sources or touching older unrelated PRs. The remaining real choices concern **MuHash/full-PQ-state root, public 32-byte output commitment security, wallet key backup and capacity**, and measurable node economics, not a wholesale rewrite of the accepted MVP.
