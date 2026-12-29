# Qaspa — Protocol Freeze and Critical Decision Register

**Status:** Detailed implementation planning; no protocol bytes, runtime result or launch readiness established by this register.

**Parent:** [Execution map](README.md). Accepted alternatives remain in [OPEN_DECISIONS.md](OPEN_DECISIONS.md). The enforceable B-to-A design boundary is in [UPGRADE_COMPATIBILITY.md](UPGRADE_COMPATIBILITY.md).

[Team execution](TEAM_EXECUTION.md) assigns shared-file ownership and H0–H7 handoffs. [Risk controls](RISK_REGISTER.md) map these decisions to failure behavior and qualification. The 19 D-items remain exact closure obligations, not additional product scope. RQ-18 (mining launch distribution, pool concentration, rented hashpower and payout architecture) is research under existing D07/D17/D18 and R19/R20; RQ-19 (network bootstrap, peer/ASN diversity, routing resilience and cross-network identity) is research under existing D02/D13/D17 and R12/R19. Neither creates a new D-item, implementation package or mandatory CI gate. [Third-pass primary-source security review](research/PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md) refines the same D03/D05 (output commitment + ML-DSA entropy), D08–D10 (backup and PQ secret lifecycle) and D19 (MuHash state-root threat and future upgrade) **without creating another D-item, approval or blocker**. The [original Kaspa PQ study](research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) records RQ-01–RQ-12 and the [second-pass review](research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) adds **RQ-13 (random vs deterministic wallet key recovery, D08–D10)** and **RQ-14 (Kaspa native-script/ZK PQ schemes and old unsafe verifier, D04/D05/D19)**. [RQ-15 wallet key-inventory capacity/lifetime](research/PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md#5-newly-observed-high-impact-capacity-issue-in-wallet-37) is additionally tracked by W under D08–D10/R22 as a **pre-public wallet availability decision**, not an H2 implementation prerequisite. All RQ IDs are research questions, not new approved D-items: especially D19/P0-15's inherited MuHash commitment/quantum-state-claim gap, D03/D05's signature security target, D06/D18's true validation cost, D08–D10 wallet durability, and D14–D16 first-A boundaries. Proposals require ordinary owner review and qualified implementation evidence before release. D17–D19 were added after the 5 December 2026 planning review; they add decisions, not packages. **New research RQ-15 (existing D08–D10, risk R22):** public-wallet lifetime policy for Wallet #37's currently bounded 1,024-key inventory, including stale-restore retention, measured larger snapshots and supported key rollover without ever deleting possibly funded keys. [Deep wallet study](research/PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md). It is **High availability research before a public wallet claim**, not a new D-item, requirement to implement HD, or blocker on H2.

**RQ-01/R21 quantified consensus-risk evidence (not a new D-item):** [reproducible hash-queue vs Merkle engineering spikes](research/UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md) distinguish history-dependent roots from canonical-set roots, identify a minimal change-of-cleanup-rule fork fixture and document the cost of extra virtual/pruning queue views. C/N D19/P0-15 remains responsible for actual root selection, snapshot trust and independent cryptographic review. No speculative accumulator, new consensus bytes, or unrelated PR merge gate follows.

**Focused new source-level Wallet research RQ-16/RQ-17 (existing D08–D12, risk R23; NOT new D-items):** [fourth-pass uncertainty audit and executable conflict PoC](research/PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) identifies an `Accepted` inference from input disappearance without proof of **the exact original txID's accepted status**, plus a still-unverified final signed-transaction-vs-consent caller contract. Assign its real Rust/selected-chain negative qualification to **P1-05/H4**, not W1/H2, Core's unrelated crypto-source acceptance or mainnet Genesis RQ-01. Alternatives/risks remain open; no extra mandatory CI or PR blocker arises solely from research.

Use the [protocol](details/PROTOCOL_BOUNDARIES.md), [wallet](details/WALLET_RECOVERY.md) and [accounting](details/CHAIN_ACCOUNTING.md) details for source inputs, logical records and atomic boundaries. Their proposals map into existing code; exact adopted fields/bytes still close here and in the one normative specification/corpus. [Composed failures](details/COMPOSED_FAILURES.md) make information limits and combined interruptions observable.

## 1. Decisions already accepted

On 5 December 2026 the owner accepted transparent PQ payments first (Stage B), receiver unlinkability later (Stage A), the other recommended engineering directions with their existing evidence conditions, and the requirement to build the common compact payment/reward format into B.

The first A release is planned to reuse the released B transaction, verification and relay contract. A feature requiring changed consensus is separate future scope. Product acceptance does not establish that this compatibility is already implemented.

**20 December owner update.** The [current directions](OPEN_DECISIONS.md#launch-decisions-of-20-december-2026) retain MuHash with limited state-assurance claims, ML-DSA-44 per input, covered key batches and solo-first mining for the first Testnet. The [13 December review](research/TESTNET_CHOICES_AND_MAINNET_REVIEW_2026-12-13.md) remains historical evidence. T32 stays isolated. For Mainnet, qualify ML-DSA-87 per input under D05/D06/D18. The [20 December owner decision in #122](https://github.com/qaspa-org/qaspa/blob/599f9300a203504e8d596cfb6d10815f7289bc50/docs/product/research/AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md#owner-decision--20-december-2026--signature-groups-deferred) closes #137's group-timing question: groups are deferred after MVP, required for neither Testnet nor the first monetary Mainnet, with no activation or future implementation commitment. Assess QuHash under D19 before selecting the commitment. Pool policy remains open.

Do not send the same alternatives back to the owner as unresolved. Engineers resolve ordinary implementation choices through source inspection, measurements and review. Escalate a concrete tradeoff only when evidence would change an accepted product/security property, such as a different security target, address format, monetary policy or public-launch commitment.

## 1a. Decision-to-package map

Phase files and task briefs cite packages, not D-items. Use this map to find which D-items a package defines or qualifies. Owner lanes follow [Team execution](TEAM_EXECUTION.md). Candidate definitions unblock implementation; runtime/review evidence closes qualification at the applicable release, as specified below. A package does not wait for its own implementation evidence before starting. P4 extensions are later A work and do not gate B.

| D-item | Closing packages | Owner lane | Needed by |
|---|---|---|---|
| D01 | P0-01, P0-14, P0-15 | Integration | E0 candidate; recheck on baseline change |
| D02 | P0-03, P0-09, P2-01, P2-02 | C, N review | E0 candidate |
| D03 | P0-06, P0-09 | C | E0 candidate |
| D04 | P0-04, P0-07, P1-01 | C | E0 candidate |
| D05 | P0-05, P0-08, P1-02 | C, W for signer | E0 candidate; documented cryptographic review under §1b before final G0 |
| D06 | P0-10, P1-03, P2-04, P0-15 | C formulas, N measurements | Formulas at E0; values at final G0 |
| D07 | P0-03, P2-02, P2-03, P2-07 | N with product owner | Parameters before G1 genesis |
| D08 | P0-11, P1-04, P1-05 | W | Before P1-04 implementation |
| D09 | B: P0-11, P1-04, P1-06; later A: P4-02, P4-05 | W | B coverage/allocation contract before receive/change/reward-key exposure; B restore qualification at G4. A extensions before G6 |
| D10 | B: P1-06, P2-08, P3-02; later A: P4-04 | W, N, S | B recovery contract before G4/G7; A receipt-history extension before G6 |
| D11 | P0-12, P3-01, P3-03 | S | Before P3-01 freeze |
| D12 | P3-02, P3-04 | S | Before G8 |
| D13 | P0-02, P3-06, P3-07, P3-08 | S (release) with product owner | Candidate profile/targets at E0; final release qualification and public-launch decision before G9 |
| D14 | P4-01, P4-03 | W | Before P4 implementation |
| D15 | P4-02, P4-04, P4-05, P4-06 | W with privacy reviewer | Before G6 |
| D16 | P2-09 preserves B artifacts; P4-07 proves later A compatibility | Integration | Preserve the qualified B fixture before publication; actual released-B compatibility proof after B release closes G6 |
| D17 | P1-05, P3-01, P3-08 | N with product owner | Policy before final G0; display/publication at B11/B16 |
| D18 | P0-10, P1-03, P1-05, P2-04 | C formulas, N measurements, product owner target | Target before E0; measured release values at final G0 |
| D19 | P0-07, P0-14 | C | Allocation rules at E0; future-upgrade procedure at final G0 |

## 1b. Owner-assigned cryptographic review

**Owner instruction, 12 December 2026:** the assistant/internal reviewers perform the project's cryptographic review. An external cryptographic reviewer or audit firm is not a prerequisite. This applies to older references to “external” or “independent” cryptographic review in the MVP, phase files, research and release ledgers; it does not remove the review work or establish a positive security result by instruction.

For the affected D03–D05/D08–D10/D19 properties, record the exact source, threat model, construction and parameters, primary-source argument, dependency/errata disposition, key lifecycle, findings and limitations. Use separate critical passes for the mathematical/property argument, implementation and end-to-end composition; another agent may challenge the analysis. Label the result **internal/AI-assisted cryptographic review**, not an independent external audit or certification. Functional E2E, cross-implementation vectors and negative validation evidence do not prove the underlying cryptographic assumption or every deployment property.

If a property remains unsubstantiated, either finish the applicable analysis or state the narrower supported claim and bring any material product/security tradeoff to the owner. Do not invent a full-PQ result, a release sign-off or a future algorithm choice. External-auditor availability alone is not a blocker.

This clarification changes the review-provider requirement only. Existing acceptance, branch protections, ordinary PR review rules, independent node/operator measurements, reproducible genesis/supply checks, non-author runbook rehearsal and public-launch authorization remain applicable in their own scope. The [priority map](PRIORITIES_AND_EVOLUTION.md) shows the current ordering; no new gate or D-item is introduced.

## 2. What closes a decision

A resolved item needs a recorded choice, rationale, exact fields/bytes or behavior, rejected alternatives, affected code and tests, the selected implementation baseline, and review evidence appropriate to the risk. A document saying that a choice is required does not close it.

The closure lists below describe the full path to qualification. Exact definitions and an explicitly identified candidate measurement envelope unblock the corresponding implementation; runtime, measurement and required review evidence close Qualified before the applicable release. They are not prerequisites to writing the code needed to obtain that evidence. Final release-critical values must be resolved and frozen before public B enablement.

Use these states:

| State | Meaning |
|---|---|
| Accepted direction | Product/engineering preference is settled; exact definition or qualification may remain |
| Defined | Exact contract and test expectations are recorded |
| Implemented | Code exists at the cited commit; this is not release qualification |
| Qualified | Applicable tests/review pass for the identified binaries and configuration |
| Deferred to A | No dependency from B except the explicitly identified shared foundation |
| Separate future scope | Excluded from both the B release and first A update |

The exact shared contract is consolidated in `docs/protocol/PQ_PAYMENT_V1.md`, with the common reference corpus at `testing/fixtures/pq_payment_v1.json` and its adjacent schema/README. These artifacts define the disposable `pq-devnet-1` implementation candidate; they do not close independent cryptographic review, final measured limits or the P0-15 release freeze. Keep the contract/corpus revision and digest aligned. Avoid parallel specifications or a generic protocol-registration framework.

## 3. Shared decisions that must close before B

### D01 — Selected source baseline and integration order

**Direction:** Consume an explicitly selected Qaspa/upstream baseline and preserve declared Qaspa invariants.

**First-B starting point, reviewed 6 December 2026:** use the default-branch snapshot [`372ee33e`](https://github.com/qaspa-org/qaspa/tree/372ee33e3d70c7935d94542f2504191a6d6f4b62) as the intake anchor, then integrate the reviewed correctness, security and compatibility slices required by B. P0-01 records the resulting implementation commit/tree before dependent bytes are frozen; this planning snapshot is not a qualified release baseline. Reconcile newer default-branch changes at intake instead of reverting them to match this historical anchor.

This sequencing does not reduce the separately assigned full synchronization scope in [PR #18](https://github.com/qaspa-org/qaspa/pull/18). Its selected implement/retain routes still require their own completion evidence. Product work consumes the relevant results once, and a change to the selected integration tree reopens only the affected contract/qualification rows. Do not launch two independent implementations of one shared result or treat completion of B's prerequisite subset as completion of the full synchronization assignment.

1. Record exact repository and commit/tree IDs for the implementation branch and each imported PR component.
2. Review the portions of PR #18 that change opcodes, signatures, serialization, resource accounting, database/P2P/RPC contracts and mining before freezing those fields.
3. Reconcile overlapping PR #19 and PR #20 crypto/storage/service work once. A file appearing in two branches is not two independent fixes or two qualifications.
4. Record whether each relevant upstream change is included, adapted or deferred. Re-run only the compatibility checks affected by that selection.
5. Freeze protocol identifiers against this selected opcode/version map; do not allocate from a stale table.

**Closure:** A reproducible baseline manifest plus an explicit dependency map. Completing every unrelated upstream migration is not a prerequisite for B product work.

Each handoff identifies the contract/corpus revision and exact producer artifact, not only a branch name. Apply Phase 0's change-impact table when that input changes; keep unaffected work moving. A candidate release is qualified before publication; record release references when that same artifact set becomes the actual B baseline consumed by A.

**Responsible:** Integration owner with protocol/wallet/service owners. **Timing:** P0, repeated when a relevant source baseline changes.

### D02 — Chain identity, genesis and address network binding

**Direction:** Explicit immutable Chain ID plus an independent reproducible genesis, with fresh allocation rules and no premine.

Define the Chain ID construction and how genesis commits to it without circular hashing. Define distinct chain identity for each supported network instance, which identifiers appear in signed messages, how RPC/P2P expose or validate them, and which local configuration identifies the expected genesis.

Concrete qualification networks can be instantiated from the settled construction before final production genesis values exist. Pin those actual test values and overrides; never present them as production qualification. Compare remote identity with trusted expected configuration on startup and endpoint change; discovering an identity from RPC does not authorize trusting it.

Record the actual source/transport trust model. A matching Chain ID/genesis response is not proof that a malicious endpoint reports correct state. An own validated node or explicitly approved remote source is a declared assumption; do not add an unplanned light-client proof system or imply one exists. Offline signing must identify which prevout/amount/network facts are trusted or independently verified.

Define the exact address HRP/namespace-to-network mapping together with D03. A displayed Qaspa name or inherited Kaspa alias is insufficient. Wallets and offline signers must know the expected chain contract; online signers also verify the node's identity and application readiness. Reject ambiguous or unsupported custom-network mappings instead of silently selecting a generic devnet.

**Closure:** Identity/manifest vectors for each supported network, successful same-network handshake and signing, and specified rejection of mismatched identities across every participating component.

**Responsible:** Protocol owner; clients consume the same contract. **Timing:** Before address/signing interoperability is frozen.

### D03 — Commitment security, address encoding and length

**Direction:** Reviewed compact PQ commitment, Bech32m address and separately versioned future invoice envelope.

These choices must be resolved together:

- hash construction, canonical public-key input and domain separation;
- commitment digest length and the intended security claim for the complete authorization construction;
- address version, suite interpretation, network binding, checksum and padding;
- supported text case, accepted lengths, canonical output and rejection of ambiguous encodings;
- identical parsing in Rust/native/WASM and every service that constructs or accepts an address.

The current codec's filename does not prove it implements standard Bech32m. Standard Bech32/Bech32m has a 90-character limit; a raw 64-byte payload alone requires 103 base32 symbols, before other fields. A 32-byte Chain ID concatenated with a 32-byte digest has the same length issue. Do not truncate a commitment, silently extend the standard, or claim a prefix alone gives cryptographic network binding.

**Recommended resolution process:** Evaluate the accepted compact 32-byte candidate against the reviewed security target. If qualified, preserve standard Bech32m and use a precisely defined network mapping with independent Chain ID checks/signing. If a different digest size is required, present that concrete security/encoding tradeoff before B, not after funds exist. Bitcoin witness-program rules are not Qaspa script-version rules merely because both use the generic checksum format.

**Required security analysis:** review the complete authorization construction under these distinct cases; a digest length alone is not a security category.

| Case | Required distinction / evidence |
|---|---|
| Independently fixed honest recipient destination | Spending requires an accepted public key and valid authorizing signature matching that commitment. An unrelated collision is insufficient. Known-secret key generation is one analysis domain, not proof that the verifier accepts only honestly generated keys. |
| Adversarially chosen keys/destinations | Evaluate collision/binding properties actually relied upon by the application; do not equate them with substitution at an independently fixed honest destination or dismiss them without review. |
| Many funded destinations | State distinct eligible commitments, exposure lifetime and quantum query/time/memory assumptions. A single-target estimate does not establish an arbitrary multi-target claim. |
| Revealed or reused public key | Account for signature forgery and remaining funds using the key after a spend reveals it; commitment hiding is not permanent protection. |
| Original secret/seed and implementation | Include actual entropy, any derivation and key/signing implementation. A larger digest cannot repair weaker key generation or raise the whole authorization claim by itself. |

Generic quantum [search](https://arxiv.org/abs/quant-ph/9605034) and [collision](https://arxiv.org/abs/quant-ph/9705002) results have different models and resource assumptions. [NIST categories](https://csrc.nist.gov/Projects/Post-Quantum-Cryptography/Post-Quantum-Cryptography-Standardization/Evaluation-Criteria/Security-%28Evaluation-Criteria%29) do not assign a category to this assembled protocol from a hash exponent. [FIPS 204](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.204.pdf) uses a 32-byte key-generation seed; its actual entropy and the signature construction remain alternative limits regardless of commitment length. These observations guide review and do not qualify the candidate.

Freeze the exact hash parameters and canonical input. [BLAKE2's digest-length parameter](https://www.rfc-editor.org/rfc/rfc7693.html#section-2.5) participates in initialization: BLAKE2b configured for 32 output bytes is not truncation of a separately computed 64-byte digest. The inspected [`OpBlake2b`](https://github.com/qaspa-org/qaspa/blob/372ee33e3d70c7935d94542f2504191a6d6f4b62/crypto/txscript/src/opcodes/mod.rs) hashes the raw stack element with `hash_length(32)`; it adds no Qaspa commitment prefix/personalization. Do not describe the historical 37-byte script as implementing a newly prefixed commitment without changing and requalifying its executable construction. Commitment separation, ML-DSA context and chain-bound signing are separate decisions.

**Closure:** Exact address/output bytes and lengths, source-supported security rationale, cross-language encode/decode vectors and a successful real pay/spend round trip.

**Sources:** [BIP 173](https://bips.dev/173/), [BIP 350](https://bips.dev/350/), and the source audit in [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md).

### D04 — Supported monetary outputs and script semantics

**Direction:** One reviewed compact, enforceably PQ output contract for B ordinary payments, change and mining rewards, reused by A.

Specify permitted output/script versions and templates, the actual verifier, and which rules apply when creating an output versus spending an existing output. Audit consensus validation, not just mempool classification. Define all inherited direct-ML-DSA, classical, generic script-hash and stealth paths as allowed under the final contract, isolated to another explicitly named profile, or prohibited in B.

Unknown semantics must not create spendable value without the required authorization. Retaining upstream files or legacy tests does not require enabling their monetary paths in Qaspa B.

Distinguish the exact no-output/no-premine genesis metadata record from spendable reward outputs. Optional nonspendable data-output features are not required merely to describe that existing distinction. Locate context-free checks separately from populated-prevout, maturity/amount/acceptance and cryptographic checks. Existing skip/cache paths require explicit valid prerequisites and revalidation boundaries; no new cache framework is required.

Invoice identifiers, expiry, customer identity and issuance status remain outside the on-chain output. No invoice-only output type is needed for A.

**Closure:** Supported-type table, complete consensus boundary review and defensive positive/negative vectors proving the selected authorization policy. No new opcode byte is assigned by this plan.

### D05 — Signing, suite, randomness and dependency lifecycle

**Direction.** Use ML-DSA-44 per input for the first operational Testnet and ML-DSA-87 per input as the Mainnet default. Qualify a chain-bound versioned signing preimage, fixed non-empty context, hedged signing and the randomness profile for each. Qualify the 87 per-input path for monetary genesis. Signature groups are deferred until after MVP; they are not a Testnet or Mainnet launch requirement and carry no activation or future delivery commitment.

Freeze exact serialization/domain/context and sighash behavior, including every mode exposed by a supported signer. Keep secret-key generation/signing policy separate from deterministic consensus verification. Confirm the chosen library API on every supported target; a version bump or a seed-buffer length is not assurance evidence.

Freeze transaction ID, full hash, witness and finalization/recalculation behavior with the preimage. Hedged signature bytes may differ; deterministic verifier decisions remain mandatory. A transaction identifier alone does not prove equivalent signature-validation inputs. The exact implemented relationship is part of UC-13 and the common corpus.

Resolve the dependency migration, current upstream advisories/errata, test vectors, key-copy/zeroization behavior and platform RNG qualification. Record the security claim actually supported. A fallback requiring reduced assurance is a concrete claim change; it cannot silently retain the higher claim.

Offline/PSKT/native/WASM paths either use the same finalized contract and pass vectors, or are explicitly unsupported in the first release. Do not leave a generic classical signer as fallback.

**Closure:** Pinned dependency/toolchain, contract vectors, deterministic verification agreement, signing/RNG failure behavior and required cryptographic review findings disposition.

### D06 — Serialization, mass, fees and admission policy

**Direction:** Actual compact-PQ transaction shape drives consensus and wallet accounting; policy is class-aware.

Freeze witness element lengths, full witness length, canonical pushes, transaction framing, signature cost, compute/transient/storage mass, transaction/block limits, fee rounding, dust and supported input counts against the selected upstream baseline.

Keep actual transport serialization and the protocol's deterministic size meter as distinct quantities. The inspected core computes compute/transient/storage components; wallet and generator helpers need agreement with the selected core formula, including actual script storage plurality and the final signed shape. A scalar fee-selection convenience must not replace independent consensus dimensions. The [protocol detail](details/PROTOCOL_BOUNDARIES.md) maps these consumers and measurement obligations.

Source check on 12 December 2026 at `a89cbc6c9017d2319d3a18241ba0ea15ce845e49`: the implemented compact PQ witness and its PQ-specific standardness cap are **3,739 bytes** (`PQ_SIGNATURE_SCRIPT_SIZE`); the earlier 4,000-byte proposal is not the current cap. Non-PQ profiles retain separate legacy bounds. Public-profile qualification still owns the final contract: if the format changes, regenerate estimates and boundaries from the final bytes. A requirement to reject legacy B monetary paths is separate from preserving bounded legacy policy for profiles/tests that still support them.

Wallet preflight, node admission and miner selection must agree. Explain an over-limit send and provide a bounded, explicitly priced plan; do not split payments or consolidate privacy-sensitive inputs invisibly.

**Closure:** Measured serialized fixtures, exact fee/mass calculator agreement, bounded-resource verification measurements and successful normal-policy relay/mining of the supported shapes.

### D07 — Monetary parameters and all reward paths

**Responsible:** Product owner decides the values; N lane implements and simulates them. **Timing:** Before G1 genesis construction (P2-02). Until then G1, G5 supply recomputation and G9 supply audit cannot close.

**Inherited defaults are a source snapshot, not a launch choice.** The [pinned mainnet parameters](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/config/params.rs) name Kaspa's DNS seeders and retain its subsidy-transition calculation, including its historical three-day outage adjustment. They contain a post-Crescendo 10 BPS setting, a pre-Crescendo 1,000 ms target and an inherited activation score; the 10 BPS field alone does not define a fresh chain's rate from genesis. Explicitly adopt or replace the seeders, block-rate/activation history and monetary parameters for Qaspa's independent genesis. A value may be retained after recorded review; copying it without that decision is not closure.

**Direction:** Fresh independent genesis, published emission/DAA parameters and open participation, using the existing PoW direction. Mainnet has an owner-accepted fixed maximum supply, with no premine or permanent minimum issuance. Testnet emission rules remain unchanged.

**Owner-selected leading Mainnet baseline, 20 December 2026.** Use a fixed maximum of **69,000,000,000 coins** and nominal **23-month** periods. At the boundary after `n` periods, cumulative subsidy is `S(n) = cap × n / (n + 36)`, with `S(0) = 0`. Accrue uniformly between boundaries. After 36 periods, or 69 nominal years, `S(36) = 34,500,000,000`. The first period issues `cap / 37` and the first subsidy reduction is `1 / 19`. The 69-year point means half issued. Emission continues beyond that point and reductions do not follow a periodic halving rule. Fees paid to miners do not add to supply.

The owner selected this working baseline for review before freeze. It authorizes no protocol activation or Testnet change. No premine or permanent minimum issuance is selected. Earlier alternatives remain research and are not selected.

**Slow start and clock selected, 22 December 2026.** Both owners agreed the working configuration:

- Six-month slow start, linear from 20% to 100% of the adjusted rate, compensated through year 23 (variant V of the [plan](execution/MAINNET_SLOW_START_PLAN.md)).
- 10 BPS from genesis, conditional on Testnet confirmation.
- One nominal month is 2,629,800 seconds, the inherited convention: 26,298,000 slots at 10 BPS.
- Genesis earns nothing. The first rewarded slot is 0.
- No special final payment of the remainder. 69 billion stays a strict ceiling.
- Keep the inherited reward mechanism: each block is priced by its own DAA score and that announced subsidy is what is paid. Replace only the formula. Small deviations from the nominal curve are accepted; exceeding the ceiling is not.
- Round the per-slot subsidy down. Rewards end after 10,000 periods, about 19,167 years.

The [DAG measurement](execution/MAINNET_SLOW_START_PLAN.md#6-dag-measurement-22-december-2026) supports the last two points. The code carries this rule as `SubsidySchedule::Capped69B`. No network selects it: that needs the fresh Mainnet genesis at DAA score 0 and a separate approval.

The [decision background and launch scenarios](research/MAINNET_ISSUANCE_AND_SLOW_START_2026-12-20.md) document the rationale, the case for each starting rate and the evidence that would change the recommendation. The [slow-start implementation plan](execution/MAINNET_SLOW_START_PLAN.md) compares the regular schedule with a six-month ramp compensated through year 23. It describes the integer reference and the measured mapping from nominal work to actual accepted BlockDAG rewards. It does not activate a ramp.

**Accepted limitation, 25 December 2026.** The bound on total issuance is conditional on how far a paid block's DAA score can lie from its nominal slot, and it is not proven for every valid DAG. The owners accept this: small deviations from parallel blocks are inherited behavior, and the 10,000 periods stay. A proof is a possible later improvement, not a condition for Mainnet activation.

**Remaining qualification.** Bind the schedule to the fresh Mainnet profile. Independently verify cumulative sums and boundaries using wide intermediate arithmetic. Check the approximately 29-billion-coin per-transaction amount limit separately from the 69-billion aggregate cap. Complete reward-path and load/resource evidence under the existing D07/D18 obligations before freeze.

**Testnet selection, updated 20 December 2026.** Keep 10 BPS from genesis, 1,000 DAA maturity, the existing test emission without premine and ML-DSA-44 per input. Use the fresh MuHash [qualification instance](../protocol/PQ_PAYMENT_V1.md#known-profile-bindings-in-the-prelaunch-candidate) while preserving the pilot. The 6 MH/s calculation behind the initial bits is provisional. Measure permitted mining equipment before freezing parameters. **28 December owner update:** Public Testnet publication requires the physical ASIC route to be qualified and running. Closed software-miner rehearsals can proceed while P2-06 is open. **29 December owner update:** Public Testnet may proceed with software mining qualification while physical ASIC testing is pending. This supersedes the 28 December hardware requirement for Public Testnet. The owner will confirm the date and final manifest just before launch after reviewing [the evidence](PRELAUNCH_IMPLEMENTATION_PLAN.md#71-owner-selected-public-testnet-target). Mainnet distribution should preserve participation opportunities over a horizon of centuries. This vision fixes no emission duration. The [schedule comparison](PRELAUNCH_IMPLEMENTATION_PLAN.md#distribution-over-decades) retains earlier alternatives. The leading baseline above supersedes them.

Specify supply units, maximum arithmetic ranges, emission/subsidy schedule, DAA and maturity parameters, fee aggregation and every BlockDAG reward construction path. Validate merge-set reward distribution and aggregate paths, not only the block producer's requested payout script.

The [reward/accounting detail](details/CHAIN_ACCOUNTING.md) separates source contribution, constructed reward outpoint, authoritative acceptance and actual UTXO entry metadata. Maturity uses that entry's score and the validator's point of view under the selected predicate; the raw containing-header score is not an interchangeable input. Freeze an independent expected ledger including excluded/fees-only branches and zero-output cases, then compare the same monetary category at a declared view.

Do not copy a block-rate, launch difficulty or slow-start policy without recording the selected parameters and their consequences. A slow-start or permissioned-mining change is outside the accepted default unless a concrete later decision changes it.

**Closure:** Deterministic genesis and supply calculations, boundary simulations, compact PQ rewards on all paths, maturity enforcement and actual reward spends.

### D08 — Wallet persistence and minimal schema evolution

**Direction:** Extend the existing encrypted storage/account abstractions with the smallest data model needed for the shared PQ path.

Freeze stable account/key/chain/suite/output identifiers. Keep ownership independent of whether a key is later used for an invoice. Treat optional purpose/label metadata as metadata, not a second account type or a different spending authority.

Before storage implementation, C and W jointly freeze one new-B secret-material encoding and the supported legacy-import boundary under [wallet recovery §3.3](details/WALLET_RECOVERY.md#33-key-material-format-and-dependency-transition). Record material kind/version/suite/length and public-key reconstruction independently of library internals. Prefer a qualified independent per-key seed; it is not a master seed for future inventory. Any supported transition preserves the same public key, destination and spending authority, with import/backup continuity fixtures.

Specify atomic durable writes, fsync/replace behavior per supported platform, single-writer/concurrency rules, interruption recovery, encryption/authentication and schema version handling. Local durable storage and a recoverable independent backup are different properties.

The same writer boundary includes background receive/change/reward allocation, signing/submission and later invoice reservations. Before first broadcast, persist original signed bytes, contract-defined identity, payment intent, inputs/change and pending state. Serialize cancellation with first submission. An ambiguous timeout never authorizes a replacement payment or automatic reservation recycling; reconcile the original transaction through its actual state.

Specify authority and lifetime per logical record: fund-control material, coverage/allocation state, original pending operation and rebuildable history/cache are not interchangeable. A late signing/background result rechecks the current operation/profile state before submission. A valid older snapshot cannot silently establish that newer exposed keys never existed; preserve recovery candidates and report incomplete state. Do not attempt a distributed transaction across unrelated files/services when one authoritative wallet record plus rebuildable projections suffices.

Use an explicit small migration for a real schema change. Avoid a migration framework, plugin registry or separate wallet database solely for A. A change that requires no schema migration should not manufacture one.

**Closure:** Fault/interruption evidence, reopen and clean-machine restore, stable key ownership, and a documented safe path for unsupported older software.

### D09 — Backup coverage, key inventory and restore semantics
**13 December owner amendment (Mainnet only):** [bounded root/mnemonic wallet plan](execution/PQ_ROOT_WALLET_PLAN.md) implements the selected RQ-13 direction before monetary genesis under existing D08–D10/G4. Random-key coverage below stays normative for Testnet/legacy. New root profiles use their separately qualified coverage, discovery and continuation rules with the same writer, signer and preserved originals; no new consensus or Testnet gate.


**Direction:** A bounded inventory of independently generated, durably stored and backup-covered keys is shared B foundation for receive, change and reward destinations. A reuses this primitive for invoice reservations; it does not introduce a second recovery system or an unreviewed HD derivation scheme.

Define a recovery package sufficient to recover the keys and their network/suite interpretation. Distinguish recovery of funds from recovery of later invoice/customer metadata. Do not claim a static old seed/backup can derive independent future random keys.

Verify backup contents through the existing export/import path and record the destination/acknowledgement policy separately. Another file on the same device does not establish resilience to losing that device. The recovery claim assumes the verified copy remains available outside the lost wallet's fault domain; report whether that is an acknowledged user-managed export or a configured automatic destination. Do not add a cloud-backup service merely to implement the initial covered inventory.

Use a small backed-up batch for B and A instead of manual backup after each payment. A key may be exposed only after satisfying local durability and the declared backup-coverage policy. This includes a fresh change key allocated during an ordinary B send and a miner's reward destination. Define exhaustion, failed backup, interrupted allocation and retry behavior. On exhaustion, stop new-key exposure and transactions requiring uncovered change; existing keys/funds remain owned and recoverable. Do not silently reuse a destination or weaken coverage to continue.

Bind coverage to the exact immutable key set, chain/suite interpretation and verified recovered contents. Reconcile a lost export acknowledgement against that identity. A transport/file-write success alone does not prove the right keys are recoverable. Intentionally configured repeated mining rewards may use one already covered payout address; the plan does not require a fresh key or backup for every block. Fresh destination allocation still uses the shared boundary.

Define artifact-specific credentials and retention. Changing the live password does not re-encrypt prior exports or revoke keys already contained in them. Bound snapshot/backup/scan and pending-operation work from measured costs; eligible journal compaction must preserve keys, unresolved original sends and the ability to reject expired retry scopes safely. No silent key deletion, future-key derivation claim or automatic coin sweep is introduced to control growth.

A restored snapshot can have keys but stale issuance metadata. Retain and scan those keys, including keys for invoices that have not yet been paid. Do not infer from zero chain activity that a key is safe to reuse for a new invoice. Retiring a restored batch from new issuance is a small, understandable alternative to distributed multi-device reservation.

**Closure:** Verify a B backup, use newly exposed receive/change/reward keys from its covered inventory, lose local wallet state, restore and spend all expected funds. Add crash/stale-journal scenarios with no automatic reissue from uncertain inventory and recoverability of late payments. State explicit limits for simultaneous cloned wallets. A can consume already-covered unexposed B inventory; a newer backup is needed only for keys/metadata not already covered.

### D10 — Recovery data availability and rescan contract

Define what information is needed to rediscover B and A funds, how scans resume, and what happens if a serving node/indexer is pruned, incomplete or unavailable. Balance discovery and full transaction history are separate capabilities.

**Owner direction, 13 December 2026:** the [project-operated history policy](QASPA_MVP.md#project-operated-history-retention--owner-direction-13-december-2026) requires launch/reference/archive nodes to use `--archival` from genesis, at least two independently recoverable full native copies in separate host/storage failure domains, and consistent backups with restore/coverage evidence. The Explorer index is supplementary; source bytes and accepted ordering must be validated under the selected chain/profile. Ordinary users retain pruning. This is accepted operational scope within D10/D13, not qualified deployment, a new D-item or a change to consensus pruning rules.

A checkpoint must bind chain identity and have a documented completeness boundary. A service starting from a recent tip cannot silently claim history from genesis. A restored wallet must not mark a partial scan complete or permanently miss a late invoice payment.

Bind scan/subscription handoff to a stated observation point and reconcile the boundary without missing late outputs. On endpoint change, recheck trusted chain identity and resume/history capability. Funds keys, invoice metadata and outgoing transaction journals have separate coverage: a key-only stale backup can recover owned funds but cannot reconstruct a lost pending intent or prove an unobserved transaction never propagated. Never automatically recreate such sends.

Current unspent discovery also cannot reconstruct already spent invoice receipts or missing business terms. State current-funds, historical-payment and metadata completeness separately. Batch retained independent destinations within declared RPC/memory limits; absence of payment or expiry never makes a possibly disclosed key safe to drop.

**Closure:** Clean rescan against the supported data source, interrupted/restarted scans, reorg reconciliation and an actionable incomplete-history result; for project launch history, prove independent native copies and genesis-to-checkpoint restoration/resumption under P2-08/P3-02/P3-07. A partial index cannot close that full-history obligation.

### D11 — RPC, SDK and service contracts

Freeze the minimum identity/capability fields needed by B clients, the representation of addresses/output classes, amounts and acceptance state, and consistent errors for unsupported chains/contracts.

Use exact integer atomic amounts or a canonical representation that survives languages with limited integer precision. Do not add network/protocol discovery frameworks: a small explicit identity/contract check is sufficient. A transport connection or a generic network enum is not complete application readiness.

All exposed paths must agree: node RPC, native/WASM client, indexer, API, socket and browser. Optional/offline clients must have an explicit support boundary; an unimplemented bridge method is not a qualified surface.

Specify complete supported ranges and overflow/rejection behavior through SQL and external representations. Compare accounting at a common checkpoint and expose lag/unavailable state. Present historical accepted receipts separately from current UTXOs/spendable balance; spending a received output does not erase its receipt history.

The range proof distinguishes individual values, current unspent stock and cumulative received/turnover. Page ordering, totals and the advertised view must be coherent; request-count limits alone do not bound a reused payout address's response. Map actual script version/bytes separately from display labels and expose source/readiness capabilities through existing responses. No automatic whole-schema widening or new snapshot service is implied.

**Closure:** Shared fixtures, live application-level identity checks, exact amount round trips and consistent accepted/reverted transaction state.

### D12 — Indexing, storage changes and events

Specify complete initial ingestion, restart cursor, idempotence, acceptance/reorg updates and late/replayed notification handling. Record whether an index is complete from genesis or a declared checkpoint. Validate both the database and what the browser actually presents.

Define the backfill/live cutover, durable effects/checkpoint boundary and progress of required derived views. Test a quiet final batch, missing referenced outputs, interruption/replay and consistent backup/restore. Publish readiness only for the range/views actually complete. Existing database transactions, entity keys and bounded catch-up are sufficient; no new event platform is required.

Map canonical monetary identity, block appearances and raw-byte provenance to distinct logical roles; one transaction can have multiple appearances without multiple credits. Define the smallest accepted-effect/progress unit and which prerequisites must already be durable. Source selection, history range, finality/acceptance observations and derived-view freshness are separate facts, not one universal synced flag.

Changing wallet invoice metadata does not itself require changing the public chain schema, storing customer/invoice identifiers in the explorer or rebuilding the entire index. Add fields or migrations only for a demonstrated service need. Rollout must protect old data and make unsupported downgrade explicit.

**Closure:** Populated database upgrade/restart, replayed event and reorg evidence, balance/history agreement, and A ingestion with unchanged B on-chain format.

### D13 — Release profiles, hardware and public-launch decision

Keep implementation qualification separate from operational authorization:

| Profile | Allowed evidence/claim | Remaining boundary |
|---|---|---|
| Local controlled development | Fast iteration and deterministic test funding on declared test-only parameters | No public-network or hardware-production claim |
| Demonstration testnet | Reproducible public or controlled demonstration with explicit test funds and reset policy | No mainnet custody/security claim; external deployment still requires a concrete authorized target |
| Public Genesis/mainnet candidate | Every applicable B release gate, reviewed final parameters, hardware reward path and published operating procedure | Launch time, budget, infrastructure and explicit go/no-go must be concrete |

Planning and local development can continue before the launch venue/budget/date is chosen. A missing ASIC result is recorded as missing hardware qualification, not hidden by a software-miner PASS. Test-only parameters never silently become mainnet parameters.

Distinguish disposable local networks and explicitly resettable demonstrations from public monetary history. Once public B funds exist, recovery preserves genesis/identity/old-output rules and history. A software rollback is not a genesis reset; disabling first A must retain all issued keys, pending sends and late-payment monitoring.

The project-operated archive policy is part of the release profile/runbook: name archive/backup owners, independent storage locations, effective archival settings, verified coverage/checkpoint and backup cadence/lag. Public Testnet evidence does not substitute for the actual Mainnet profile's retention/restore receipt. Keep local pilot progress independent of as-yet-unqualified public storage failure domains.

**Closure:** Profile-specific manifest, actual qualification evidence and, for external launch, a reviewable deployment/release decision.

## 4. Decisions before A, with no additional B dependency

### D14 — Invoice envelope, payment semantics and minimal UX

Define a bounded canonical envelope carrying the same B destination and explicit chain/contract identity, with optional requested amount and advisory expiry. Select required fields and parsing rules in the A specification; do not add encrypted on-chain discovery or an invoice signature scheme without a demonstrated requirement and separate analysis.

Define partial, excess, late, duplicate and repeated payments; whether an amount is a request or a strict wallet instruction; and how the sender confirms the exact amount/destination. An old sender may pay a validated ordinary B destination through an explicit compatible flow, but dropping invoice constraints silently is not interoperability.

Use a trusted delivery channel or user verification for the recipient association. The output commitment alone does not authenticate who sent an invoice.

No automatic refund follows an excess/duplicate/late payment. A refund is a separate user-confirmed payment to a separately verified destination; input addresses do not authenticate a refund recipient. Do not add a refund engine or new authenticated identity scheme to satisfy this boundary.

**Closure:** P4 envelope vectors and sender/recipient E2E, bounded parsing and no new consensus/relay semantics.

### D15 — Invoice lifecycle and privacy behavior

Specify durable issuance and retry identity, payment detection, reorg transitions and retention of keys after payment/expiry. Avoid treating an invoice as cryptographically unusable after a wallet label changes.

Commit canonical invoice bytes, immutable terms and retry mapping before outward publication. Same retry identity/terms return the same persisted invoice; changed terms conflict. Cancellation, lost acknowledgement or uncertain publication never make a potentially disclosed destination fresh again. After stale restoration, use a small explicit local retry scope and report missing journal guarantees; no distributed idempotency service is required.

Define fresh-change behavior and coin selection that preserves useful key labels without building an anonymity engine. Explain links created by co-spending, old-to-new transfers, public invoices, service queries, timing and amount correlation. No retroactive anonymity or confidential-amount claim.

**Closure:** P4 state transitions and limited privacy claim reviewed; recovery never deletes a key merely because an invoice is marked paid, expired or archived.

### D16 — Compatibility release proof

Use the actually released B binaries/configuration as the comparison baseline. Demonstrate that A-created transactions use the same output/witness semantics, are admitted under the same policy, relay, mine, validate and remain correctly indexed by those B components.

The default first-A user journey is opening/updating the same wallet, preserving the same account/funds, and enabling optional invoices after new-key backup coverage is ready. It must not require a token swap, sweep, bridge, new genesis, replacement account or unconditional full rescan/reindex.

Only an actual schema change triggers a safe local migration. Original backups/data remain recoverable; unsupported software downgrade is rejected clearly rather than corrupting data. No automatic node/miner rollout is added to a wallet-only feature.

**Closure:** The matrix in [Qualification plan](QUALIFICATION_PLAN.md), measured upgrade behavior and the same-chain release rehearsal. Failure of compatibility sends the feature back to design; it does not silently broaden first A to a consensus upgrade.

### D17 — PoW security and confirmation policy

**Problem:** Qaspa's accepted kHeavyHash direction permits compatible external ASIC miners to participate. If early Qaspa hashrate is small relative to that available fleet, an external participant could dominate it and reorganize accepted history. This is a conditional threat model, not a measured hashrate forecast. Post-quantum spending authorization does not protect against reorganization.

**Direction and owner boundary:** keep the accepted open-participation/PoW direction. Before launch the product owner and N lane record the honest/attacker hashrate assumptions, their uncertainty and the resulting confirmation guidance. A confirmation count cannot guarantee safety while an adversary can sustain dominant effective hashrate; the policy must state this limit rather than label a finite depth safe under every assumption. A different PoW, merge-mining or checkpointing would require a separately approved consensus/trust-model change and is not added to B by this decision.

**Responsible:** Product owner with N lane. **Timing:** Policy assumptions and presentation contract before final G0; implemented display and publication qualify with B11/B16 before B release.

**RQ-18 input (research only):** before the final D17/G9 Mainnet decision, compare initial hashrate distribution, ASIC supply/availability, rented kHeavyHash, pool-operator concentration versus underlying miner ownership, template-selection control, payout custody and any pool/sharechain attack surface. The existing solo-first Stage B sequence remains in force while this evidence is collected; whether pool support is needed at Mainnet is an owner decision. No mitigation is selected by this research note.

**Closure:** a published confirmation depth or time together with its assumptions and limits; the existing wallet/explorer transaction state shows confirmations without promising deterministic finality (P1-05, P3-01); reorganization handling preserves honest pending/accepted/reversed state. G9 publishes external-hashrate concentration risk and an explicit boundary for withholding payment acceptance/credit or requiring a new risk decision when the stated assumptions are no longer credible. This is an operating policy, not a claim that software can observe every hidden miner or prevent dominant-hashrate reorganization. R19.

### D18 — PQ throughput, bandwidth and reward consolidation budget

**Problem:** the historical [compact ML-DSA-44 candidate](https://github.com/qaspa-org/qaspa/blob/3696ea1683149d370ec1a84a90e84235a77f0592/docs/plans/PQ_STEALTH_RECEIVE_V1.md) has about 3,739 authorization bytes per spent input, including the public key, signature and framing. This is not the entire transaction or a measured CPU cost. The compact output and final signing format still require D01–D06 qualification.

**Source-derived illustration, not a benchmark or current relay result.** For an empty-payload native transaction with the historical 3,739-byte unlocking-script candidate and two 37-byte outputs, the [pinned deterministic size meter](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/mass/mod.rs) gives `S(n, 2) = 94 + n × (52 + 3,739) + 2 × (18 + 37)`. That meter explicitly need not equal serialized transport bytes.

| Conditional calculation using the pinned constants | What it establishes |
|---|---|
| One input and two outputs: `S = 3,995`; transient mass `4 × S = 15,980` | A modeled resource charge for this exact candidate shape |
| Six inputs/two outputs: transient mass 91,800; seven: 106,964, against the 100,000 standard-transaction limit | Six inputs fit this dimension alone; other admission/resource rules still apply |
| A 2,000,000 block-mass budget divided by 4 gives 500,000 size-meter units; `floor(2,000,000 / 15,980) = 125` | A transient-only upper bound for identical one-input payments before reserving other block work; not measured block capacity |
| Sustaining that modeled budget at an assumed 10 BPS gives 5,000,000 size-meter units/s, or 432 billion/day | A workload assumption for measurement; not 5 MB/s of actual network traffic or 432 GB/day of retained disk |

The inputs come from the [transient factor](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/constants.rs), [parameter snapshot](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/config/params.rs) and [standardness checks](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/mining/src/mempool/check_transaction_standard.rs). That source also applies separate compute/storage conditions, script-class checks and a per-input signature-script bound that the proposed compact witness does not yet satisfy. Therefore it does not currently qualify this candidate as an ordinary relayed payment. Actual wire framing, peer propagation, verification work, reward transactions, database/index overhead and retention must be measured separately under the selected profile. Do not infer a TPS or verification-time ratio from signature length.

**Reward-spending scope:** P1-05 already includes ordinary multiple-input payments; excluding an automatic intermediate-transaction flow does not exclude combining a bounded set of mature rewards in one ordinary spend. First qualify that existing path, including explicit self-payments to covered destinations where supported. A sequence of separately authorized spends using confirmed outputs may meet the agreed operating profile without a new automatic engine. Requests beyond the supported shape must fail before the first broadcast with a useful limit/cost explanation. An explicitly included existing multi-step flow, or a changed reward granularity, is a separately justified choice under P1-05/D07, not an automatic prerequisite created here.

**Owner-selected measurement target, 13 December 2026 (Europe/Kiev):** **10 ordinary payments/second for 60 minutes**, native **Linux x86_64, 4 CPUs, 16 GiB RAM, SSD**, with **100 Mbit/s** as the network target. This is an experiment target, not a proven capacity/minimum specification. Node/relay measurements and durable-wallet lifetime are separate qualifications. Record actual CPU allocation, storage, bandwidth/topology, co-located processes and any difference from the target. The 80% one-input/two-output, 20% two-input/two-output mix and exact acceptance/accounting details are the engineering experiment in [the implementation plan](PRELAUNCH_IMPLEMENTATION_PLAN.md#72-owner-selected-operating-target-and-engineering-experiment-for-d18); they do not authorize automatic consolidation, a wallet-cap bypass or a new monetary policy. D07 separately records the accepted 10-BPS-from-genesis Testnet choice.

**Responsible:** C lane formulas, N lane measurements, product owner for the target. **Timing:** Target before the E0 candidate; candidate implementation is measured and release values close at final G0.

**Closure:** recompute the supported shapes on D01's exact source/fork/activation configuration; PR #18 is an intake plan, not itself an activated mass-rule change. Publish measured capacity and resource use for the declared workload, including actual transport bytes and retained-disk assumptions. Demonstrate bounded multi-input reward spends and reject unsupported oversized requests before submission (B05/B06/B09/B15). Check the orphan/unconfirmed admission order so an approved witness reaches the applicable class-aware limits; do not globally relax bounds to obtain a green result. If ordinary B spending cannot meet the agreed reward workload, resolve that concrete gap before qualification instead of silently adding automatic consolidation or changing rewards. R05, R20.

### D19 — PQ suite versioning and future migration path

**20 December 2026 implementation disposition.** Keep MuHash for the first operational Testnet, preserve the pilot and keep T32 exclusively on its research branch. Evaluate QuHash for a separate Mainnet genesis. The [implementation plan](PRELAUNCH_IMPLEMENTATION_PLAN.md#1-post-quantum-state-binding-and-recovery) leaves D19/R21 open pending evidence for state, import and recovery.

**Problem:** B freezes one reviewed authorization/commitment suite and rejects unsupported semantics. A later suite change consequently needs a separately designed protocol upgrade. This is compatible with Phase 0's exclusion of a generic activation framework and with first A remaining a wallet/service update over the exact released B contract.

**Decision:** do not build an activation framework in B. P0-07 records the identifier allocation/reservation rules and preserves rejection of unsupported or reserved encodings; it does not prematurely assign a particular future algorithm or promise that a new ScriptPublicKey version is the required mechanism. P0-14 records the future change procedure: independent review, explicit activation/compatibility rules, preserved public-chain identity/history and a wallet recovery/migration plan. The exact new suite, address/opcode/output representation and activation are selected in that future scope.

Migration by ordinary spends to a newly supported destination is possible while the old authorization remains trustworthy and the owner retains its keys. Repeated receipts alone do not expose a compact key-hash destination's public key; spending reveals it, and reuse then associates that exposed key with remaining or later payments. Exposure does not prevent a planned migration before a break. After the old authorization or commitment security is compromised, this plan cannot promise exclusive owner-controlled migration or protection of every old output.

**Longevity clarification (13 December):** treat 10/20/100-year horizons as custody, recovery and transition scenarios, never a guaranteed lifetime for 44, 65 or a state commitment. Before Mainnet, reassess current cryptanalysis/standards/errata and measured whole-payment costs; a larger parameter set is not an automatic response to quantum news. Preserve released output meanings, dormant-owner access and historical verification in any future design; reserved identifiers alone do not make migration safe. No compulsory sweep, expiry of inactive funds, privileged recovery or generic activation framework is selected. The [review triggers and compatibility boundaries](research/TESTNET_CHOICES_AND_MAINNET_REVIEW_2026-12-13.md#4-long-lived-ownership-and-future-changes--d19) refine this existing D19 obligation.

**Responsible:** C lane. **Timing:** Allocation/reserved-value behavior at the E0 candidate; written future-upgrade boundary at final G0.

**Closure:** unsupported/reserved-encoding rejection fixtures in the existing corpus; a short migration section in `PQ_PAYMENT_V1.md`; reviewed claims distinguishing pre-compromise migration from recovery after a break. First A does not depend on implementing or activating a second suite.

## 5. Items explicitly outside this freeze

- Confidential amounts, sender anonymity, hidden transaction graph or network anonymity.
- ML-KEM discovery and reusable public payment codes for first A.
- A different PoW algorithm or miner-access restrictions.
- Generic protocol negotiation/plugin frameworks, a second wallet authority or a new event bus.
- Mandatory pool, faucet, Flutter or all-platform rollout for the first CLI B release.
- A release date, throughput promise or security certification inferred from LOC or a document score.

## 6. Review and update discipline

Before implementing a work package, check its relevant D-items and the selected source baseline. Update the canonical contract and corpus together when a pre-release field changes. Record consumers affected and rerun their relevant checks.

After B is released, its accepted validation/serialization contract and monetary history are immutable compatibility inputs for first A. Keep accepted bytes separate from optional wallet metadata and presentation. Any proposed future consensus change requires a separately described activation/migration design; do not mutate the meaning of existing B outputs.

Use the phase documents for code steps and the qualification plan for evidence. This register should remain a list of exact closure obligations, not a substitute for implementation or an accumulating collection of vague research notes.
