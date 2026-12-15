# Qaspa — Priorities, full-PQ assurance and evolution

**Updated:** 12 December 2026, Europe/Kyiv. **Source reviewed:** master `a89cbc6c9017d2319d3a18241ba0ea15ce845e49`. **Status:** owner-requested planning and research synthesis; proposed ordering, not approval of a replacement accumulator, public parameters, deployment or new feature.

This is the front door for deciding **what matters next, why, and what can wait**. The [MVP](QASPA_MVP.md), [Decision Register](DECISION_REGISTER.md), [release checklist](LAUNCH_READINESS_CHECKLIST.md), [remaining-work ledger](REMAINING_WORK_LEDGER.md) and phase documents continue to own scope, decisions, acceptance and package estimates. This map introduces no new D-item, work package or CI gate. It does not reopen completed qualification merely because a new planning document exists.

## 1. Recommended direction

1. Complete the accepted transparent-PQ Stage B product and its public-network qualification. Keep ordinary payments, change and mining rewards under the same strict authorization contract.
2. Resolve the state-authentication claim under **D19/R21** before freezing the public B release. If the intended Mainnet claim is full PQ protection of monetary authorization **and authenticated state**, make the commitment choice before monetary genesis. A deliberately bounded testnet claim can support continued experimentation; it cannot be relabeled a fully PQ Mainnet.
3. Preserve ML-DSA as the current payment-signature direction. Review the exact implementation, dependencies, entropy and key lifecycle; a competitor's new prototype is not a reason to replace a standardized reusable-key scheme.
4. Preserve the accepted **B → A** boundary. First A is optional private invoice receiving over unchanged B rules. It is not confidential amounts or an anonymous transaction graph.
5. Defer general ZK, a generic VM, new accumulators beyond the bounded comparison, new PoW and broad upgrade machinery until a concrete product benefit justifies them.

**Review responsibility:** the owner assigned cryptographic review to the assistant/internal reviewers on 12 December 2026. External-auditor availability is not a release dependency. The canonical [owner-assigned review mode](DECISION_REGISTER.md#1b-owner-assigned-cryptographic-review) preserves substantive review obligations and the distinction between review, tests and a security argument; it does not claim external certification.


**Detailed implementation:** follow the [six-priority implementation plan](PRELAUNCH_IMPLEMENTATION_PLAN.md) for source paths, sequencing, scope limits, concrete decision proposals and closure evidence. The owner requested implementation and repeated internal review on 13 December 2026; T32 is the controlled state-commitment candidate, with public activation still dependent on actual qualification.

### Launch decisions to keep in view

The deeper [prelaunch design research](research/PRELAUNCH_DESIGN_DECISIONS_2026-12-12.md) checks current Qaspa code against concrete lessons from Bitcoin, Ethereum, Cardano, Zcash, Monero and release-security practice. It distinguishes irreversible disclosure/lost secrets, expensive protocol migrations and ordinary later features. These six rows summarize existing decisions; they are not new gates.

| Focus | Required result and urgency | Existing plan |
|---|---|---|
| **PQ-authenticated state** | Close the positive state/root/header/snapshot argument. Public G0 needs a disposition; the intended full-PQ monetary Mainnet claim needs the substantive guarantee before genesis | D19/R21; P0-14/15, P2-08 |
| **Public identity and authorization** | Select the public genesis/Chain ID/profile and exact monetary contract; publish supported signer targets. Current production signing is Linux x86_64 | D02–D05/D13; G0/G1/G2 |
| **Monetary and mining assumptions** | Freeze emission, BPS-from-genesis, DAA/maturity and expected rewards before genesis; publish conditional confirmation guidance and the Mainnet pool/solo decision | D07/D17; G1/G5/G9 |
| **Resource budget** | Qualify the declared hardware/payment/reward workload under actual wire, compute, memory and storage limits; do not reuse development defaults as a public capacity claim | D06/D18; G3 |
| **Wallet lifetime and recovery** | Resolve the public support promise against **1,024 retained keys and 1,024 retained operations**, including spent/resolved entries. Numeric limits can evolve; keys, backups and originals must remain usable | D08–D10/R22; P1-04/05/06, G4/G7 |
| **Release and data compatibility** | Complete the existing artifact/profile/wallet/DB/API support contract before public distribution. Retain B outputs, backups and original pending transactions to check future spendability | D10–D13/D16; P2-09/P3-06–08, G9 |

**Best small implementation candidate:** wallet-format read/write compatibility in the existing Services release manifest, provisionally **50–120 changed implementation + focused verification LOC** after choosing canonical version ownership. It belongs with the existing Services continuation, not a second release framework. The dossier separates this candidate from cheap documentation/reconciliation and from substantial state-commitment, public-profile or wallet-capacity changes.

Unresolved public parameters do not suspend the controlled pilot or unrelated implementation. First A, hardware/offline signing convenience, broad ZK and a general VM remain separate later work; full A implementation is not added as a B prerequisite.

## 2. What is already established, and what remains a different claim

The bounded fixes/research delivery in Qaspa PRs [#74](https://github.com/qaspa-org/qaspa/pull/74), [#75](https://github.com/qaspa-org/qaspa/pull/75), [#77](https://github.com/qaspa-org/qaspa/pull/77), [#80](https://github.com/qaspa-org/qaspa/pull/80) and [#82](https://github.com/qaspa-org/qaspa/pull/82) is merged. The retained final runtime source is `dc419bdfd23d1fb5ad8270c3b6ee8716aeeff576`; the reviewed master adds documentation only. Its same-source Mining → Wallet → Services qualification passed, including the H4 supplement and seven browser tests without skips, failures or flakes. See [Mining](https://github.com/qaspa-org/qaspa/actions/runs/48867666737), [Wallet](https://github.com/qaspa-org/qaspa/actions/runs/48867666878), [Services attempt 2](https://github.com/qaspa-org/qaspa/actions/runs/48867666721) and the linked PR receipts.

This is useful completed evidence. It must not be recounted as missing implementation or treated as a proof of every cryptographic assumption. The final run did not execute a new full-depth pruning test; the separate retained full-depth evidence remains attached to its original source and profile.

| Property | Existing evidence or design | Remaining obligation and timing |
|---|---|---|
| PQ authorization of payment, change and reward spends | ML-DSA-44, chain-bound signing, compact output and strict witness candidate; cross-implementation corpus and actual money-path E2E | D03–D05 implementation/parameter review, entropy, dependency disposition and final supported monetary classes before public G0 |
| Destination and transaction binding | Explicit hash domains, canonical candidate encodings and signed intent | Assess the actual preimage/collision/multi-target properties relied upon, including composition with signatures; do not infer a system security level from one digest width |
| UTXO state, snapshots and accepted headers | Inherited MuHash; import/store-integrity fixes and recovery evidence | D19/R21 still needs the exact quantum state-binding argument or a selected, reviewed replacement; fixed accepted root, admissible state and snapshot trust must be explicit |
| Key ownership and recovery | Covered random key inventory, durable storage and original signed-byte recovery on the qualified B path | D08–D10 lifetime, stale backup, supported platforms and conditional rotation/delegation behavior; before exposing the affected keys/features |
| History selection and mining | Real PoW/reward qualification and controlled recovery evidence | D07/D17/D18 public network/economic assumptions, confirmation policy, independent topology and operational release evidence |
| End-to-end public release | A substantial controlled-profile implementation exists | Public identity/profile, infrastructure, hardware claims and final release evidence remain governed by the release checklist; this map is not a new launch receipt |

Source details: [PQ Payment v1](../protocol/PQ_PAYMENT_V1.md), [MuHash opening research](research/UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md), [crypto assurance checks](research/CRYPTO_ASSURANCE_CHECKS_2026-12-09.md), [research index](research/README.md).

## 3. Urgency: what the recent quantum news changes

Google's 31 March 2026 disclosure and the corresponding **21 August 2026 PRX Quantum** paper substantially reduce modeled resources for breaking 256-bit elliptic-curve cryptography on a future fault-tolerant quantum machine. Their headline superconducting estimate is conditional on the specified hardware/error-correction assumptions. These papers do not report an operating machine routinely breaking blockchain wallets. NIST's final **27 October 2026 IR 8547** likewise addresses migration planning; it is not a prediction of an exact quantum-computer arrival date. [Sources: Google, PRX Quantum, NIST IR 8547 in §11.]

**December updates:** the **8 December 2026 preprint** by Khattar et al. studies reduced online latency using future networked fault-tolerant quantum machines. It is a conditional resource model, not a deployed wallet compromise. The defensive engineering inference is that short block intervals or hiding a classical public key until spending are not substitutes for PQ authorization. Separately, **NIST's 3 December 2026 statement** says it remains confident in its PQ standards after assessing the reported recent research, urges faster PQ migration, and is reconsidering the lifetime of quantum-vulnerable standards. The statement supports urgency; it supplies neither a Q-day date nor certification of Qaspa's implementation. [December primary sources in §11.]

The **5 December Anthropic/OpenAI statement** addresses separate AI-assisted mathematical findings. It says NIST PQ standards are unaffected and the findings are not an immediate public threat; methods are not disclosed. Do not merge these news items into a claim of working quantum hardware or infer a specific undisclosed break of ML-DSA, ECC or MuHash. That statement is an additional migration signal, not a public technical attack demonstration.

**Engineering inference:** preparing the contracts now is urgent because changing ownership rules after funds exist is expensive. A precise calendar prediction is unnecessary for that conclusion. Qaspa already addresses the most direct classical-signature migration problem through PQ authorization from its own genesis. The news does not establish a break of ML-DSA, nor does it settle MuHash state security.

Use three distinct statements:

- **PQ payment authorization:** the selected signature and its integration protect permitted spends under stated assumptions.
- **PQ authenticated monetary state:** accepted history, headers and snapshots also bind the permitted UTXO state under a stated quantum threat model.
- **Network and operational security:** consensus economics, availability, bootstrap, key custody and distribution of trustworthy software have their own assumptions. PQ signatures do not prevent dominant-hashrate reorganizations, compromised endpoints or lost backups.

The desired long-term claim should name these properties and residual assumptions. “Fully PQ” must not mean unconditional immunity to all future cryptanalysis or all blockchain failures.

## 4. One ordered view of the work

The order below is a recommendation within existing scope. Tasks in different owner lanes can proceed concurrently. “Before” names the affected release/property boundary, not a dependency on every unrelated PR.

| Order / milestone | Highest-value result | Existing authority | Why now / what can wait |
|---|---|---|---|
| **Now: finish the B security definition** | One supported authorization contract, explicit security target, dependency/entropy disposition and measured validation limits | D03–D06/D18/D19; P0-04–15 | Cheap to settle before public outputs exist. Preserve qualified code and fix concrete gaps rather than reimplement it |
| **Now: decide authenticated state** | A precise retained-MuHash claim or one selected replacement with a credible security and integration case | D19/R21; P0-14/15, P2-08/G7 | Required disposition at public G0. For the preferred full-PQ monetary claim, resolve the substantive gap before Mainnet genesis |
| **Before public B qualification** | Independent identity/genesis/profile, public bootstrap, exact release artifacts, wallet/service recovery and honest API state | D02/D07–D13; G0–G5/G7–G9 | Existing controlled E2E is a foundation. It does not replace the public profile and actual deployment qualification |
| **Before exposed services/features** | Bounded public Stratum resources; safe behavior for any exposed master rotation/delegation | Existing issues [#78](https://github.com/qaspa-org/qaspa/issues/78), [#76](https://github.com/qaspa-org/qaspa/issues/76) | Both were open at this source check. #78 matters when exposing the bridge; #76 is conditional on that public Rust wallet feature, not evidence of an ordinary CLI exploit |
| **Before monetary Mainnet** | Reproducible supply, measured network assumptions, confirmation policy, bootstrap/operator diversity, recovery and launch rehearsal | D07/D13/D17/D18; G9 | Public test funds and real monetary promises differ. Pool policy is a decision; pool implementation is conditional, not silently mandatory or silently unnecessary |
| **After B: first A** | Optional privately delivered one-time PQ invoices, covered keys and unchanged-B compatibility | D14–D16; P4-01–08/G6 | Useful privacy improvement; may ship after Testnet or Mainnet. A-specific decisions are not additional B dependencies |
| **As usage justifies** | Better wallet UX, merchant integration, measured capacity/storage improvements and selected pool support | Existing P1/P2/P3 scope; separate decisions where required | Fix observed user/operator costs. Do not add a second wallet authority or duplicate services merely to prepare for scale |
| **Later, on a concrete use case** | Confidential amounts/graph privacy, ZK applications, additional signature suites or richer contracts | Separate future scope under D19 | Potentially valuable, but each requires its own protocol/security/resource design. No current B or first-A dependency |

Funding, distribution and commercial hypotheses already have a [separate evidence-led strategy](research/QASPA_MONETIZATION_STRATEGY_AND_ROADMAP_2026-12-11.md). This map does not duplicate it or approve spending, partners, listings or a launch date.

## 5. Contracts worth settling before users depend on them

Scores are reviewer judgments, not measured readiness or security probabilities. **Benefit** and **cost of deferring** use 1–10, where 10 is highest. Most of these contracts already exist as candidate definitions; the action is final disposition and qualification, not a new framework.

| Contract / decision | Freeze or preserve | Benefit / cost of deferring | When later changes become expensive |
|---|---|---:|---|
| Identity and domain separation — D02/D05 | Public profile → genesis → immutable Chain ID → signing/address/P2P/RPC expectations; trusted expected identity rather than trusting endpoint advertising | 10 / 10 | Public network state, addresses and third-party integrations exist |
| Authorization and canonical bytes — D03–D05/D19 | Suite, destination commitment, exact signed intent, witness, txID/full-hash rules; unknown monetary semantics rejected; identifier allocation rules | 10 / 10 | Outputs are funded under the old rules; a reserve byte does not make a future verifier active |
| Monetary rules — D07/D17/D18 | Emission, block rate/activation history, DAA, maturity, reward arithmetic and fees; disposition of inherited defaults | 10 / 10 | Changing the monetary contract after genesis affects existing holders and miners |
| State and snapshot authentication — D19/R21 | Canonical record/key/root meaning, accepted-header anchor, import trust, pruning/reorg and persisted-view consistency | 10 / 10 | Roots are in historical headers and databases; replacement needs consensus and state-transition compatibility |
| Resource accounting — D06/D18 | Separate wire size, deterministic meter, CPU, transient/storage mass and retained disk; measured supported transaction shapes | 10 / 9 | Public clients/miners rely on admission and fee rules; limits cannot be casually changed as configuration |
| Keys, backup and signing journal — D08–D10 | Material kind/version/suite, save-before-exposure, covered random inventory, original-byte retries and honest stale-restore guarantees | 10 / 9 | The first key is exposed or funded. A later update cannot recreate an independent key absent from an old backup |
| APIs and truthful state — D11/D12 | Exact integers, missing/unsupported capabilities, expected identity, accepted/reorg/pending meanings and completeness limits | 8 / 8 | Wallets, explorers and merchants depend on published contracts; protocol validity must not vary with peer capability negotiation |
| Future changes and first A — D14–D16/D19 | Preserve old output meaning; separate future suite activation/migration; retain B artifacts for A qualification | 7 / 6 | Later work must support existing funds. Define the boundary now; implement A-specific behavior and future verifiers later |

**Useful preparation with little code:** version existing data formats, reject unsupported semantics, keep canonical reference vectors, retain release binaries/configuration and restore fixtures, and write the pre-compromise migration boundary. These are ordinary extensions of the existing contracts.

**Avoid speculative implementation:** no generic crypto registry, dynamic consensus plugin loader, second authoritative root, unpriced verifier hook, parallel permission store, mandatory account abstraction or universal upgrade engine. Adding an unused execution surface now creates obligations before it creates user value.

Different contracts become costly at different boundaries: public monetary state for consensus/history, first exposed keys for recovery, and first external consumers for API/data compatibility. Seed locations and numerical wallet caps can change later; past disclosure and missing independent secrets cannot be undone by an update. The first A compatibility boundary is stricter: it must run over unchanged released B rules, so retain those exact artifacts before publishing B. See [protocol boundaries](details/PROTOCOL_BOUNDARIES.md#11-public-funds-changes-and-handoff-completion) and [upgrade compatibility](UPGRADE_COMPATIBILITY.md).

## 6. A bounded path toward the full-PQ claim

### 6.1 Define the claim before selecting an accumulator

Within existing P0-02/D19, maintain a compact claim matrix: protected property; adversary and trust assumptions; exact construction/parameters; source revision; mathematical argument; implementation and runtime evidence; unresolved premises. State the target separately for honest fixed destinations, chosen commitments, many targets, fixed accepted state roots and state transitions.

The review must cover:

- Signature suite and implementation, supported signing modes/context, entropy, secret handling and applicable dependency/standard errata.
- Key-hash/address/transaction commitments, domain separation and canonical encoding; the property required at each link in the authorization chain.
- UTXO leaf admissibility and unique outpoints, canonical state meaning, root-to-header binding and the actual source of snapshot authority.
- Validation from history versus importing a snapshot, selected-parent/reorg behavior, persisted views and restart/rollback correctness.
- Key generation, coverage, restore and signing lifecycle; authenticated software/release and trusted endpoint assumptions relevant to the claimed deployment.

Do not assign every layer the signature algorithm's NIST category. Do not translate a generic quantum query bound into a practical physical attack. Conversely, failing to construct an attack is not a security proof.

### 6.2 The two honest state routes

| Route | What it permits | What it does not establish |
|---|---|---|
| Retain MuHash with a reviewed, bounded claim | Continue the existing implementation and qualified PQ payment path; a declared experimental/testnet state-security boundary | A completed quantum state-binding proof merely because no fixed-header alternative state was constructed |
| Select and qualify a PQ-oriented state commitment | Seek a stronger property-by-property whole-chain claim using a construction whose assumptions and integration are justified | Automatic security from a “hash based” name, a toy benchmark or successful E2E |

The [completed MuHash research](research/UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md) does not show that Shor alone produces a valid alternative snapshot beneath a fixed accepted header. It also does not close the positive PQ state-binding argument. Abstract subset collisions, fixed-target openings and consensus-admissible UTXO states remain distinct problems.

### 6.3 Preferred next comparison if stronger state protection is selected

**Reviewer recommendation, not an adopted design:** compare the retained MuHash baseline with one conventional canonical hash-based authenticated state tree, such as a compressed sparse Merkle/Patricia construction over canonical outpoints. Reuse existing hash primitives, serializers, storage batches and accepted UTXO deltas. This reduces reliance on a new algebraic accumulator assumption, but does not settle digest parameters or performance.

The transaction Merkle tree already present in a chain is not a ready mutable UTXO database. A serious candidate must account for deterministic tree form, leaf/internal-node separation, persistent nodes and garbage collection, virtual/pruning views, atomic updates, reorg versioning, snapshot import and actual RocksDB I/O. Compare equal workloads and crash/recovery conditions; the retained [three-way engineering spikes](research/UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md) are evidence to reuse, not production qualification.

Choose digest widths from the required quantum binding/preimage properties and the complete root/header composition. Widening one internal hash does not strengthen an unchanged outer commitment automatically. Changing a BLAKE2 digest-length parameter is also a protocol construction change, not merely printing more bytes.

**Stop condition for the comparison:** select a justified candidate and implementation boundary, or retain the bounded claim with a recorded reason. Do not start an unlimited survey, build three production accumulators, or add dual roots to avoid making a decision. Any accepted replacement then updates the single normative contract/corpus and qualifies its actual consensus, storage, IBD and recovery consumers under existing gates.

### 6.4 Internal review evidence

The assigned reviewer performs separate critical passes over (1) threat/property and primary-source arguments, (2) exact source/dependencies/encoding/key lifecycle, and (3) composition and release evidence. Another agent may challenge the reasoning, but this remains internal/AI-assisted review. Record findings, disposition, sources and limitations. Cross-implementation vectors and real negative/functional tests support implementation confidence; they do not prove the hardness assumption or provide hardware side-channel certification.

The owner instruction removes an external-review procurement dependency. It does not require accepting an unsupported claim or concealing a remaining mathematical premise.

## 7. Code estimates: what is and is not being quoted

Unless stated otherwise, LOC means changed handwritten implementation plus focused tests/configuration, excluding generated/vendor code, lockfiles and the bulk of research prose. These are planning envelopes, not a new source measurement or calendar commitment. The old residual ledger was written before subsequent merges; do not treat its totals as the current amount of missing code.

| Work | Existing envelope | Complexity / confidence | How to use it |
|---|---:|---|---|
| State commitment replacement, **only if selected** | **+1,500–4,000+ LOC** | High; confidence **3/10** from the ledger | Conditional redesign/integration and requalification envelope. Wider headers or substantial storage redesign can exceed it. Not a quote for “all full-PQ security” |
| First A, P4-01–08 | **1,860–4,050 LOC** | **7.5/10** complexity; **5.5/10** phase confidence | Existing phase envelope; shared B signer, outputs, fees and covered inventory are not counted again |
| Public Testnet B remainder in the dated ledger | **900–2,500 LOC**, historical | Confidence **5/10** at that snapshot | Requires fresh reconciliation with already merged work before scheduling or quoting a remainder |
| Additional Mainnet work in that ledger | **300–900 LOC**, historical | Confidence **4/10** at that snapshot | Narrow economic/operational preparation envelope, not the full cost of a Mainnet launch or cryptographic assurance |
| Pool accounting, only if selected | **+1,500–3,000 LOC**, conditional | Confidence **3/10** | Separate decision; not automatically part of B or necessary to implement merely because it appears here |
| Security argument, review and retained-source disposition | No meaningful LOC total | Depends on the property and unresolved premises | May require no production changes or reveal a substantive redesign; lines of prose/code cannot certify it |
| Confidential amounts/graph privacy or general ZK | **Not estimated** | Design/use case not selected | Do not reuse the first-A estimate for a different privacy protocol |

Source: [Remaining Work & Acceptance Ledger](REMAINING_WORK_LEDGER.md) and [Phase 4 §6](phases/PHASE_4_PRIVATE_RECEIVE.md#6-estimates). These rows are **not additive**: the candidate B ledger and a conditional redesign may overlap; review is not a line item of missing code.

The practical answer is that a selected conventional state-root integration is plausibly **a few thousand additional lines**, not a rewrite of the whole blockchain. The main uncertainty is proving and correctly composing the selected property, not typing the accumulator function. No defensible total LOC guarantee for a “fully PQ blockchain” exists at this planning stage.

## 8. Stage A: useful optional privacy after launch

First A adds a fresh, privately delivered one-time payment invoice backed by the existing ordinary PQ destination. It includes safe allocation, a saved invoice journal, exact retry behavior, discovery/receipt lifecycle, restore coverage and warnings about reuse and linked spending. It is **conditional receiver unlinkability**, not complete transaction anonymity.

Amounts, public transactions, spending links and timing remain observable. A sender knows the invoice it received; publication, reuse, co-spending and remote-RPC correlation can weaken the privacy claim. It does not hide historical B activity or retroactively anonymize old funds. Confidential amounts, sender anonymity, hidden graph, reusable payment codes and network anonymity remain separate scope.

| Existing Phase 4 package | LOC |
|---|---:|
| P4-01 — invoice envelope/parser/fixtures | 180–400 |
| P4-02 — reservation/journal/retry | 350–750 |
| P4-03 — payer and address-only compatibility | 180–400 |
| P4-04 — discovery/lifecycle/outpoint/reorg | 250–500 |
| P4-05 — migration/restore/coverage | 250–550 |
| P4-06 — privacy behavior/change/query disclosures | 150–350 |
| P4-07 — qualification against unchanged B binaries | 400–850 |
| P4-08 — release/documentation package | 100–250 |
| **Total retained phase envelope** | **1,860–4,050** |

The estimate includes the phase's focused qualification/release work; do not add all documentation lines to it or count already implemented B foundations twice. It is not a fresh count of A-only work completed or remaining. Re-estimate after covered-batch restore and the first invoice payment through actual unchanged B binaries.

**May ship after Testnet or Mainnet:** yes, under the accepted design. P4-07 must show that the exact released B nodes accept normal A transactions without changed genesis/Chain ID/asset, verifier, output, sighash, witness, mass, rewards or relay policy. Wallet/service updates retain existing accounts, keys, backups and pending original sends. No mandatory bridge, new account, sweep, full reindex or node/miner upgrade is assumed.

**Before B:** preserve the shared B contracts, qualified binaries/configuration/checksums and populated wallet/backup fixtures. **Before A:** close D14–D16 and qualify G6. The complete A envelope/lifecycle implementation is not a new pre-B gate. A proposal requiring a consensus change is outside the accepted first A and must be estimated separately.

Source: [Phase 4](phases/PHASE_4_PRIVATE_RECEIVE.md), [B-to-A compatibility](UPGRADE_COMPATIBILITY.md), [MVP privacy boundaries](QASPA_MVP.md).

## 9. ZK and attractive future features

**ZK is not required for current PQ payments or first A.** It becomes useful when a concrete product must prove a hidden fact, validate an off-chain computation, or verify a confidential state transition. Possible later examples include confidential amounts with conservation proofs, application-specific settlement or compact proofs for constrained clients. Each also needs commitments, authorization, data availability/recovery and cost limits; adding a verifier alone does not deliver the product.

“ZK” does not imply “PQ.” Pairing-based Groth16 on BN254 is not PQ. A hash-oriented proof system still requires review of its full stack: commitments, transcript, setup assumptions where applicable, recursion and the exact verifier/dependencies. Current Kaspa's legacy native STARK incident is a practical reason to avoid freezing a large unneeded proof stack into consensus. See the [corrected ZK source review](research/PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).

Prepare only the D19 boundary now: old output meanings remain stable; unknown semantics fail closed; a future suite/proof rule has explicit activation, resource and migration design; ordinary owner-controlled migration is promised only while old authorization remains sound and keys are available. Reserving identifiers does not remove the need for a future consensus upgrade.

The highest-value near-term differentiators remain coherent PQ custody from genesis, restore that preserves spending authority, real payment/mining/service operation and later optional compatible privacy. A generic VM, cross-chain bridge or custom signature family is not a necessary addition to obtain those benefits.

## 10. Kaspa: useful comparison, no automatic adoption

Checked primary sources on 12 December 2026 distinguish deployed infrastructure from proposals:

| Direction | Observed status | Implication for Qaspa |
|---|---|---|
| Toccata covenants/programmability | Official docs report Mainnet activation on 30 June 2026 | Useful execution infrastructure; does not itself prove PQ signatures or PQ state authentication |
| KOC hash-based vaults | December author experiment, pinned at `d04d0fd9e954c4d781154c7406402d7db5a502c3`; reported measurements are local VM runs | Interesting direct-script approach without general ZK; one-time-key lifecycle is substantial. Its argument explicitly excludes MuHash and is not a network-wide PQ proof |
| Hash queue | Author research note updated 6 December; canonical order/history and recovery obligations matter | A candidate to understand, not a selected production replacement |
| P2MR, LtHash, Falcon | P2MR and LtHash proposals remain open; the native Falcon verifier remains Draft at this check | Key hiding, state commitments and signature verification are different layers; none is evidence of completed whole-network PQ migration |
| Current state root | Reviewed upstream master `eb30fc43b56c33662c45cd3d1ee69c35fc652690` still uses MuHash | No claim that the experimental alternatives have replaced the live source path |
| ZK deployment guidance | Official Inline ZK and Based Apps docs mark native STARK `0x21` unsound/deprecated; generic Groth16 `0x20` is active but not PQ | Do not copy a legacy verifier or confuse the SDK remediation with a complete PQ protocol |

**Version correction:** node `v2.1.0`, published 22 September 2026 at `01b532e8b553523216471682649693af92f0fd16`, does **not** contain the later SDK update/deprecation merge `68bd2e91cddbdcdca5e59357344c7e26f2d6d97b` from 23 November. Current docs require `kaspa-txscript-zk-sdk >= 2.2.0` and `RISC Zero >= 3.1.0` for the relevant new Groth16 applications. Node release and SDK versions are different artifacts. The earlier research's release-assignment and documentation-discrepancy wording is corrected in the source dossier.

No confirmed unified Kaspa PQ deployment deadline is inferred. Qaspa's recommendation remains to use the simplest justified construction for its own product and threat model. Borrow requirements and compare evidence; do not adopt a prototype because it is recent.

Source: [corrected deep review](research/PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md), official [programmability](https://docs.kaspa.org/programmability), [Inline ZK](https://docs.kaspa.org/programmability/inline-zk) and [Based Apps](https://docs.kaspa.org/programmability/based-apps). Upstream source provenance is recorded by plain revision and relative paths: `consensus/core/src/muhash.rs`, `crypto/muhash/src/lib.rs`; KOC `README.md`, `docs/cryptography.md`, `docs/wallet.md`. Reading these sources does not authorize upstream contact.

## 11. Sources and maintenance

Primary external sources supporting the current-news interpretation:

- Google Research, **31 March 2026**, [Safeguarding cryptocurrency by disclosing quantum vulnerabilities responsibly](https://research.google/blog/safeguarding-cryptocurrency-by-disclosing-quantum-vulnerabilities-responsibly/).
- Babbush et al., **21 August 2026**, [Securing Elliptic Curve Cryptocurrencies against Quantum Vulnerabilities: Resource Estimates and Mitigations](https://journals.aps.org/prxquantum/abstract/10.1103/j3xf-bw18), PRX Quantum 7, 031001.
- Khattar et al., **8 December 2026**, [Quantum attacks on elliptic curve cryptography within the block times of most cryptocurrencies](https://arxiv.org/abs/2612.13694v1), preprint; conditional resource estimates, not an observed attack.
- NIST, **3 December 2026**, [Statement on Implications of Recent Research on Cryptographic Security](https://www.nist.gov/pqc/nist-statement-implications-recent-research-cryptographic-security).
- Anthropic/OpenAI, **5 December 2026**, [Joint statement on recent advances in cryptography](https://www.anthropic.com/news/joint-statement-cryptography); unpublished methods, explicit NIST-PQC limitation.
- NIST, **27 October 2026**, [IR 8547: Transition to Post-Quantum Cryptography Standards](https://csrc.nist.gov/pubs/ir/8547/final).
- NIST, [FIPS 204: Module-Lattice-Based Digital Signature Standard](https://csrc.nist.gov/pubs/fips/204/final), including its **31 July 2026** potential-errata notice. A standard's publication does not certify Qaspa's chosen software implementation.
- Construction references for review, not drop-in UTXO designs: [RFC 9162 §2.1](https://www.rfc-editor.org/rfc/rfc9162.html#section-2.1) and [RFC 7693](https://www.rfc-editor.org/rfc/rfc7693.html).

Update this front door when a release profile is selected, a D-item materially changes, an affected implementation lands, or primary cryptographic evidence changes the claim. Retain the source revision and distinguish **recommended / defined / implemented / qualified / deferred** using the Decision Register. Do not mark an entire phase complete from a merged plan or a passing unrelated check.

For actual implementation, update the relevant existing package and canonical contract. For current checks, read their exact source and receipts. Do not turn old failed/queued logs into a current blocker, and do not turn a skipped check into PASS. Further testing should resolve a concrete changed property or required gate rather than restart every completed workflow.
