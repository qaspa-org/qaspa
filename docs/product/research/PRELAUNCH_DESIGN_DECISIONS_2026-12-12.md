# Decisions worth settling before Qaspa's public launch

**Reviewed:** 12 December 2026, Europe/Kyiv. **Implementation baseline:** master `a89cbc6c9017d2319d3a18241ba0ea15ce845e49`. **Separate candidate inspected:** Services PR #55 at `2f46444e058528e0c2a5041ac01e2f8fc12334a7`, still open/draft at this check. Candidate-only features below are not attributed to master.

**Purpose:** identify choices whose benefit is unusually large before users, funds or integrations depend on them; compare concrete lessons from other chains; distinguish small preparation from a protocol redesign. This report supports the [priority map](../PRIORITIES_AND_EVOLUTION.md), [MVP](../QASPA_MVP.md), [Decision Register](../DECISION_REGISTER.md), [release checklist](../LAUNCH_READINESS_CHECKLIST.md) and their existing D/P/G items. It creates no new work package, gate, chosen consensus rule or launch authorization. Accepted transparent PQ B first, optional receiver-unlinkability A later, fresh genesis and open participation remain in force.

The owner assigned cryptographic review to the assistant/internal reviewers. Apply the [recorded review mode](../DECISION_REGISTER.md#1b-owner-assigned-cryptographic-review): complete the substantive argument and implementation review without an external-auditor procurement dependency. Review, successful E2E and mathematical security premises remain different evidence.

## 1. Findings that change the practical priority

The most valuable prelaunch work is to close contracts already present in the code. Qaspa already has chain-bound PQ signing, strict compact outputs, explicit key material, covered random inventory, durable original-transaction recovery, exact monetary JSON, development genesis and recovery checks. Rebuilding these as new frameworks would spend effort without resolving their actual public-release questions.

Six decisions deserve continued attention:

| Priority / existing decision | Question to close | Latest useful boundary | Concrete closure artifact |
|---|---|---|---|
| **1. Authenticated state — D19/R21** | What positive quantum property binds the admissible UTXO state to an accepted header, including snapshot/recovery? | Public G0 needs an honest disposition; the intended full-PQ monetary Mainnet claim needs its substantive state guarantee before monetary genesis | Property/threat/anchor argument and selected construction, with affected P0-14/15 and P2-08 evidence |
| **2. Public identity and authorization — D02–D05/D13** | Which genesis, Chain ID, monetary classes, exact bytes and signer platforms does this release support? | Before constructing the public genesis and publishing funded addresses/clients | Reproducible public profile, supported/rejected/reserved-value table, protocol/corpus and target matrix; G0/G1/G2 |
| **3. Monetary and mining assumptions — D07/D17** | Which emission, BPS-from-genesis, DAA, maturity and confirmation assumptions are promised? | D07 before G1 genesis; D17 assumptions before final G0, with the Mainnet operating decision at G9 | Parameter manifest, independent expected reward/supply ledger and published confirmation limits |
| **4. Sustainable resource budget — D06/D18** | What ordinary payment/reward workload works on the declared hardware, at the selected limits and fees? | Before the public profile's G3 and advertised capacity | Distinct resource units, bounded workload measurements, wallet/node/miner agreement |
| **5. Wallet lifetime and recovery — D08–D10/R22** | What happens when retained keys or operations reach capacity, and what can an older backup recover? | Before promising a long-lived public wallet or exposing affected keys | Capacity/retention/support contract; qualified continuation if selected; existing P1-04/05/06 and G4/G7 |
| **6. Release and data compatibility — D10–D13/D16** | Which artifacts, wallet/DB formats, API coverage and update/rollback pairs are supported? | Before public distribution and third-party integrations | Complete the existing release manifest and runbook; retain released B artifacts under P2-09/P3-06–08; G9 |

These are a focus list within the existing plan, not six extra approvals. A decision about the public state claim does not suspend unrelated wallet, mining, services or documentation work. The [closed shared pilot](../QASPA_MVP.md#closed-shared-pilot--owner-clarification-9-december-2026) can retain its declared controlled profile; it must not silently acquire Mainnet claims.

## 2. Three different reasons to act early

### 2.1 Information that cannot be recovered by a later software update

- **Already disclosed transaction information.** Later privacy can improve future activity; it cannot make an earlier public amount, destination or relationship secret. B's transparent history therefore remains transparent after A.
- **Independent secret material absent from every surviving backup.** A later program cannot derive an independently generated key from an older, unrelated seed. Qaspa's covered inventory addresses this before exposure; preserve that boundary through updates.
- **History or receipts absent from every retained source.** A current UTXO snapshot does not contain the complete sequence of previous payments. “Can recover current funds” and “can reconstruct all history” need separate support claims.

These are actual information limits. They do not imply that every node must retain an archive, that a new HD design is necessary, or that confidential transactions must become a B requirement. The relevant existing contracts are [wallet recovery](../details/WALLET_RECOVERY.md), [B-to-A compatibility](../UPGRADE_COMPATIBILITY.md) and D10–D12.

### 2.2 Changes that remain possible but acquire a migration burden

A new state commitment, signing interpretation, output authorization, identity domain or monetary schedule can be technically deployable later. Once public history or funded outputs exists, the design must account for old rules, old clients, old keys, activation and rollback. This is the main clean-genesis advantage.

Different parts of one feature have different deadlines. Genesis and Chain ID are historical/domain commitments; bootstrap seed addresses and ports can change. Wallet retention semantics protect ownership; the numerical capacity limit can change. Resource units need stable meaning; policy coefficients need not be promised immutable forever.

**Preserving an output's balance and authorization text is not enough.** A later release can still make spending impractical by dropping its wallet builder, rejecting its backup format or changing resource limits. Preserve representative B outputs, populated backups and original pending transactions with the release artifacts; future compatibility checks must exercise recovery and spendability, not merely compare balances.

### 2.3 Ordinary later additions

An improved wallet UI, an offline signing exchange format, hardware signer integration, first A and better indexing can be built after launch if their interfaces preserve the released B rules and durable data. Their eventual implementation is not free, but installing unused machinery now is not necessary preparation.

A reserved type number is only an allocation convention. It does not activate a verifier, make old nodes accept new money semantics or remove a future consensus-upgrade requirement.

## 3. What the current source already provides

The following is a source audit, not a new runtime qualification. The completed Mining/Wallet/Services receipts remain in the [research index](README.md); old planning rows about unfinished merged PRs are not a new backlog.

| Contract and source | Already present at the stated source | Remaining public choice / small useful action |
|---|---|---|
| **Signing intent and identifiers.** [PQ preimage](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/consensus/core/src/hashing/pq_payment.rs), [transaction hashes](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/consensus/core/src/hashing/tx.rs) | Chain ID, suite/version/mode, input references and context, amounts, authorization and outputs are bound by the candidate. Ordinary txID and full hash intentionally cover different fields | Close the existing field/consumer/corpus map. A fresh hedged signature can preserve txID while changing full hash; retry preserves the original signed transaction. No second signer/envelope is missing |
| **Strict money paths.** [Isolation](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs), [UTXO context](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs), [coinbase](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/consensus/src/processes/coinbase.rs) | PQ-enabled profiles enforce compact output/spend classes, including reward paths; contextual class validation precedes the script-skip branch | Ensure the selected public profile enables these paths. Complete the supported/rejected/reserved table rather than adding permissive future monetary semantics |
| **Signer target.** [Payment wrapper](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/crypto/mldsa/src/payment.rs) | Production key generation/signing is restricted to Linux x86_64 | Publish this support boundary. macOS TLS or Windows regression success does not qualify their signing path. Other targets require the existing platform/entropy review, not a documentation claim |
| **Network identity.** [Genesis](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/consensus/core/src/config/genesis.rs), [parameters](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/consensus/core/src/config/params.rs), [handshake](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/protocol/flows/src/flow_context.rs) | Reproducible unfunded development genesis; PQ network identity includes Chain ID and genesis, checked before working flows | Public profile/bootstrap is still a separate choice. The standard `MAINNET_PARAMS` has `pq_chain_id: None`; it is not a public Qaspa launch profile. Expected identity comes from trusted configuration, not merely the endpoint's advertisement |
| **Authenticated state.** [UTXO commitment](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/consensus/core/src/muhash.rs), [header hashing](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/consensus/core/src/hashing/header.rs) | Canonical UTXO data enters MuHash and the state commitment enters header hashing. Duplicate-import and persisted-store revalidation fixes already exist | Resolve the exact positive quantum binding claim under the accepted-header model. Do not recount those import fixes as unimplemented or describe a production replacement as a small hash substitution |
| **Resources.** [Mass](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/consensus/core/src/mass/mod.rs), [standardness](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/mining/src/mempool/check_transaction_standard.rs) | Compute/transient/contextual storage accounting and profile/class-aware policy. Current compact PQ witness/cap is **3,739 bytes**; raw compact script body is **32 bytes**, with ScriptPublicKey version 1 separate and TxOut framing excluded. Ordinary supported shape is **1–6 inputs / 1–2 outputs** | Measure the selected public workload/hardware and keep transport size, deterministic meter, CPU, memory and retained storage distinct. The old 4,000-byte cap/37-byte script proposal is not the implemented contract |
| **Wallet storage.** [Payment inventory/journal](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/wallet/core/src/storage/payment_keys.rs) | Independent `ml-dsa-seed` material with explicit version/suite, commitment reconstruction, coverage, restore and originals. Batches up to 64; **1,024 total retained keys** and **1,024 retained operations**, including spent/resolved records | Close lifetime/retention behavior. These are two different capacities, not a claim of exactly 1,024 lifetime payments. Existing retry does not create another operation; repeated rewards may reuse the configured payout key |
| **Services.** [Exact Sompi codec](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/services/api/internal/shared/types/sompi.go), [analytics SQL](https://github.com/qaspa-org/qaspa/blob/a89cbc6c9017d2319d3a18241ba0ea15ce845e49/services/api/db/sqlc/queries/stats.sql) | Payment amounts use canonical quoted uint64 decimal. Some analytics aggregates use signed bigint/float8. Separate #55 adds finer coverage/readiness and browser freshness behavior | Publish exact money versus approximate/unsupported analytics and historical/current-funds capabilities. SQL analytics casts do not establish rounded payment balances. Reuse #55's work rather than creating another readiness system |
| **Release bundle, #55 only.** [Manifest implementation](https://github.com/qaspa-org/qaspa/blob/2f46444e058528e0c2a5041ac01e2f8fc12334a7/services/release-bundle/release.py) | Closed artifact set, source/tree, tool/build/lock inputs, protocol/corpus, profile/genesis and DB compatibility; explicitly development/pq-devnet-1/Linux x86_64 | `wallet_pq` is a presence boolean, not wallet-format read/write compatibility. Extend this manifest after identifying canonical version owners. Dependency ranges remain an explicit reproducibility limitation; the manifest is not automatically a production-authenticity proof |

## 4. Lessons from other chains and release systems

### 4.1 Bitcoin and Ethereum: freeze identity and signed meaning

**Observed history.** [EIP-155](https://eips.ethereum.org/EIPS/eip-155), Final, added a Chain ID to signing while retaining the older signature interpretation. Bitcoin's deployed [BIP-141](https://bips.dev/141/) retained txID and introduced a witness-aware identifier; [BIP-143](https://bips.dev/143/) changed signature-message construction in the new witness context and bound the input amount.

**Qaspa inference — D02–D05/D10–D12:** preserve the already implemented domain and field map before public consumers depend on it. Name what an identifier proves: outpoint/payment identity, complete transaction content or exact saved bytes. This is a high-benefit review/documentation task if the current candidate is retained, not a request to copy Bitcoin sighash modes, witness discounts or a new wire envelope.

### 4.2 Ethereum: changing the state structure later carries historical compatibility

**Current proposal status.** [EIP-7864](https://eips.ethereum.org/EIPS/eip-7864) is Draft and leaves its final hash choice unresolved. It describes a new binary tree alongside a frozen legacy MPT and later migration; compatibility includes historical proof and access-cost issues. [EIP-6800](https://eips.ethereum.org/EIPS/eip-6800) is Stagnant. The [official roadmap](https://ethereum.org/roadmap/verkle-trees/) describes a changed research direction, not a completed Mainnet conversion from Verkle to binary trees.

**Qaspa inference — D19/R21:** settle the intended state property before monetary history fixes the commitment into headers. Reuse the existing canonical-record and comparison work. A hash-tree candidate still needs Qaspa-specific transition/reorg/pruning/storage/IBD analysis. Ethereum's account layout, proof priorities or draft hash choice do not determine the design, and the proposal supplies no measured estimate of Qaspa migration cost.

### 4.3 Ethereum and Cardano: persistent state has a cost, but pricing affects usability

**Primary examples.** Final [EIP-1884](https://eips.ethereum.org/EIPS/eip-1884) repriced state-related operations; its compatibility discussion warns about callers relying on fixed gas budgets. Cardano's [exchange integration guide](https://developers.cardano.org/docs/developers/exchange-integrations/) describes output-size-related minimum ADA. Its **Open** [CPS-0037](https://cips.cardano.org/cps/CPS-0037), updated October 2026, documents small-payment and coin-selection friction: the minimum is ordinary value controlled with the output, not a fee or separate refundable deposit. It is a problem statement, not an adopted remedy.

**Qaspa inference — D06/D18:** evaluate persistent UTXO growth and the ordinary payment experience together. Keep the distinction between accounting units, fees, policy and consensus. Measure reward accumulation, bounded multi-input spending and actual signed shapes under the chosen public profile. Qaspa already has storage mass; this evidence does not select Cardano-style deposits, rent, expiry or automatic consolidation.

### 4.4 Bitcoin: reaching the tip is not the same as validating all history

**Production example.** Bitcoin Core's [AssumeUTXO design](https://github.com/bitcoin/bitcoin/blob/master/doc/assumeutxo.md) checks a snapshot against a source-configured hash and validates earlier history in the background. This is a bootstrap trust model, not Bitcoin's consensus UTXO commitment. [Core 28.0](https://bitcoincore.org/en/releases/28.0/) changed the snapshot dump format, requiring older snapshots to be recreated. [Core 32.1](https://bitcoincore.org/en/releases/32.1/) exposes background-validation state separately from reaching the tip.

**Qaspa inference — D10–D12/D19:** preserve different meanings for format integrity, authenticated state, current tip, checked history, queryable history and wallet discovery. Use existing capabilities/status fields and #55's continuation. Do not add a second chainstate manager or imply every user requires an archive node. Snapshot validity also does not establish possession of missing wallet secrets.

### 4.5 Zcash and Ethereum: extensible formats need explicit mandatory semantics

**Primary examples.** Final [EIP-2718](https://eips.ethereum.org/EIPS/eip-2718) addresses ambiguity from fitting new transaction meaning into old encodings, while retaining legacy compatibility. [ZIP-316](https://zips.z.cash/zip-0316) is revision-dependent: the [official index](https://zips.z.cash/) marks revision 0 Active, revision 1 Withdrawn and revision 2 Draft. The draft introduces stronger must-understand and receiver/privacy distinctions; it is not all deployed behavior.

**Qaspa inference — D03–D05/D14–D16/D19:** distinguish material version, signature suite, signing mode, script version, address representation and API version. Reject unknown monetary meaning and prevent silent fallback from a promised privacy/PQ mode. Optional transport metadata can evolve later. A richer address wrapper is not needed for B; an address-version reserve is not authority to change existing funded outputs. First A still has to satisfy unchanged released B.

### 4.6 Monero: a tiny parameter can encode a large monetary promise

**Production contrast.** Monero's [official FAQ](https://www.getmonero.org/get-started/faq/) describes tail emission of 0.6 XMR per block, beginning in June 2022, as continued miner subsidy. Its monetary direction differs from a finite-cap promise.

**Qaspa inference — D07/D17:** specify emission, subsidy arithmetic, rate history and security-budget assumptions before genesis. The engineering size of a constant is not the economic or governance size of changing it after distribution. This comparison selects neither tail emission nor a new cap for Qaspa, and does not show that any subsidy guarantees adequate honest hashrate. Keep accepted PoW/fair launch; choose unresolved public values through the existing decision.

### 4.7 Bitcoin wallets: preserve ownership metadata now; add signing conveniences later

**Primary examples.** Deployed [BIP-174](https://bips.dev/174/) defines interchange for partially signed transactions, including offline workflows. Deployed [BIP-380](https://bips.dev/380/) explains the role of descriptors in identifying the scripts and origins needed to find funds.

**Qaspa inference — D08–D10:** retain explicit material/profile/script interpretation, actual coverage and original-operation data in the existing backup format. Then a later offline exchange format or hardware client has a stable integration point. This does not require implementing PSBT, a descriptor language or Bitcoin-style HD derivation before B. Independent random keys cannot be recovered by assuming their metadata implies deterministic derivation.

### 4.8 TUF: build identity and release authority are separate

**Primary release-system reference.** The [TUF specification](https://theupdateframework.github.io/specification/latest/), version 1.0.37 at this check, separates trusted root metadata, signing roles, versions, expiration and rollback protection.

**Qaspa inference — D01/D13:** source/tree and artifact digests answer which bytes were built; users also need an explicit trusted publication/bootstrap route and a supported update/recovery policy. Complete the existing release contract rather than adopting an entire updater framework. TUF is not a blockchain feature, and using it would not automatically make software authenticity post-quantum. No new release key hierarchy or production signature claim is selected here.

## 5. Small preparation with a high expected return

Scores below are engineering judgments, not measured returns, readiness percentages or probabilities. Benefit and confidence use 1–10, higher is greater; complexity uses 1–10, higher is harder. Estimates count only the named increment, excluding copied/generated code and the already completed foundation.

| Preparation | Why it is useful now | Incremental estimate / judgment | Existing owner and closure |
|---|---|---|---|
| Reconcile public identity, exact signed fields and version allocation against the existing candidate | Avoid ambiguity before funds and consumers exist | **0 new runtime LOC** if retaining current semantics; decision/review effort still required. Benefit 10, complexity 3, confidence 9 | C/N/W under D02–D05; protocol/corpus and profile agree, existing G0–G2 |
| Publish signer targets and wallet lifetime/retention boundaries | Prevent a small controlled wallet being presented as indefinitely scalable or cross-platform | Capacity/support table about **30–70 documentation lines**, not a capacity fix. Benefit 9, complexity 2, confidence 9 | W/C under D08–D10 and platform assurance; explicit exhaustion, stale restore and supported continuation |
| Reconcile exact monetary/API fields, ranges and coverage | Integrators know which money values are exact and which views are incomplete | About **30–80 documentation lines** if existing supported scope is retained. Benefit 8, complexity 3, confidence 8 | W/S under D10–D12; no duplicate #55 readiness implementation |
| Add wallet-format compatibility to the existing release manifest | Prevent a protocol-compatible update/downgrade from silently misreading durable wallet data | Provisional **20–50 implementation + 30–70 focused verification LOC**, total **50–120**. Benefit 9, complexity 4, confidence 6 | W/S under P3-06/08; first identify canonical outer/payload/material format owners and supported read/write pairs |
| Preserve the exact released B binaries, profile, corpus, representative outputs, populated-wallet restore fixture and original pending transactions | Make future compatibility claims reproducible against what users actually ran | Reuse P2-09/release-artifact work; no separate additive LOC quote. Benefit 9, complexity 3, confidence 9 | C/N/W/S as already assigned; retain provenance now, run A's G6 only when A exists |
| Correct current-versus-proposed byte descriptions | Eliminate inconsistent inputs to estimates and integration decisions | Documentation correction in this delivery: D06 identifies the implemented **3,739-byte** PQ cap. Benefit 7, complexity 1, confidence 10 | Existing D06/protocol authority; no runtime limit changed |

**Estimation boundary:** “0 runtime LOC” means the immediate action is disposition/reconciliation of implemented behavior, not that a public release is finished at no cost. A public network profile, capacity extension, commitment replacement or newly selected resource rule needs its own estimate after selection. These rows overlap existing packages; do not sum them with historical ledger estimates or charge completed H3/H4/H5, import fixes or Wallet #58 again.

For the manifest increment, closure should check the selected writer/reader compatibility and supported downgrade pair against real wallet fixtures; merely testing that a JSON field exists is insufficient. Preserve funded keys and unresolved originals. An unsupported downgrade must stop clearly before a destructive write. Source ownership and the current outer/payload/material versions must be read from their authoritative definitions, not copied as permanent magic numbers into a new manifest authority.

### Wallet capacity deserves an explicit product decision

The two retained caps are concrete, but they are not evidence of lost existing funds. Exhaustion stops operations needing a new key or operation record; existing recovery/resume paths remain meaningful. Increasing a bound is a different task from safely changing retention.

Before a public long-lived wallet promise, choose the supported model under D08–D10: a clearly bounded deployment or a qualified continuation with preserved ownership. Assess retained keys, unresolved and resolved operations, old backups, late incoming payments and resource limits together. Do not delete “spent-looking” keys, silently recycle addresses, require forced sweeps or introduce a new HD model as a quick fix. A simple numeric increase may be sufficient for a stated profile only after its memory/storage and supported lifetime are justified.

### Release compatibility is distinct from consensus compatibility

The current #55 manifest is a useful base. Extend it rather than create a new release database. Identify the **effective profile**, not only a git SHA or binary version: artifact digest, genesis/Chain ID, canonical contract revision and consensus parameters, with operator policy recorded separately. The same binary can run under different settings; a configuration flag must not silently change the promised monetary rules. Reading the same chain does not ensure an older binary can safely read a newer wallet, journal or SQL schema. Preserve the source, artifacts and allowed transitions; software rollback must never be shorthand for a new genesis or dropped keys.

The estimated small manifest change does not include a production signing service, automatic updater, multi-platform qualification or an exact dependency-lock rebuild. Those remain separate, explicitly selected release needs.

## 6. Attractive features: what to preserve now, what to defer

| Idea | Useful preparation now | Later implementation / why it is not a new B gate |
|---|---|---|
| **First A receiver unlinkability** | Covered fresh keys, no public invoice/owner metadata, preserve B artifacts and privacy wording | Existing P4/G6 after B. Ordinary public B history stays public; A does not hide amounts or the spend graph |
| **Offline/hardware signing** | Canonical intent, trusted network/profile, exact prevout amounts/authorization, explicit material formats | Add a transport/UI/device adapter against the existing signer contract when a supported user need exists |
| **Stronger authentication of state / constrained-client proofs** | Decide D19's actual binding property and consumers before monetary genesis | A replacement or proof protocol is substantive consensus/storage work. Do not add a second root or promise light-client trust minimization from an unauthenticated RPC response |
| **PQ multisignature, social recovery or vault-like policies** | Preserve old output meanings and reject unsupported types | Define a concrete authorization/recovery product separately. Existing compact single-key outputs do not gain new authority retroactively; generic hooks now would expand the attack and maintenance surface |
| **Confidential amounts or a private transaction graph** | Be precise that B and first A do not provide these properties | Requires its own commitments/proofs, conservation, recovery and resource model. Cannot erase already public history and should not be disguised as a small first-A extension |
| **ZK applications, native assets or a general VM** | Keep type ownership and upgrade boundaries explicit; avoid unpriced or permissive verifier slots | Needs a product case and full-stack PQ/consensus review. Modernity alone supplies no benefit estimate and no reason to block ordinary payments |
| **Pool/template-selection improvements** | Keep the existing RQ-18 evidence and Mainnet D17/G9 decision visible | Choose only after Qaspa-native reward/variance/concentration analysis. Solo qualification does not settle the Mainnet pool question; no new pool or PoW is selected here |
| **Archive and merchant tooling** | Declare current-funds versus history/receipt capabilities and which history sources survive | Improve storage/indexing and operator tooling as needed; do not require archival data on every node or treat a snapshot as the missing history |

The opportunity is to preserve narrow, unambiguous extension boundaries. It is not to preinstall every possible feature. First A has an especially concrete constraint: it must work with the actually released B network rules, not merely with a future client also called B.

## 7. Bounded continuation inside the accepted plan

1. **C with N:** close the public claim/profile questions in D02–D07/D18/D19. Keep the substantive state argument separate from the completed import implementation. If a stronger commitment is selected, scope its production work and affected qualification before assigning it; do not infer approval from this report.
2. **W with C:** publish the platform/capacity/recovery contract against the source above. Select any capacity continuation only after retention semantics are clear. Reuse merged wallet implementation and the existing W handoffs.
3. **W/S:** finish the existing Services continuation, exact API coverage and release-data compatibility. The manifest increment is a candidate small implementation task for that workstream, not parallel ownership of its shared files.
4. **N/product owner:** finalize the existing monetary/confirmation/public-operator inputs. Do not turn development maturity, inherited rate history or a software-miner receipt into public parameter or hardware approval.
5. **Integration:** retain the exact B release artifacts and source-bound receipts. Apply the existing [qualification plan](../QUALIFICATION_PLAN.md) and [release checklist](../LAUNCH_READINESS_CHECKLIST.md) for the selected profile; first-A and speculative features remain later.

Research uncertainty in one lane does not suspend useful independent work in the others. Concrete public parameters, production credentials or a final external launch decision may require the owner when that step is reached; this report neither invents them nor prevents preparation and review beforehand.

## 8. Provenance and maintenance

Qaspa source links above are pinned to the reviewed master or the explicitly separate #55 candidate. Recheck the owning implementation before turning an estimate into an assignment. External sources were read as primary specifications, official release notes or project documentation on 12 December 2026. Their status labels matter: deployed behavior, open problem statements, draft designs and our engineering inferences are deliberately distinguished.

Existing deeper sources remain authoritative for their bounded evidence:

- [Protocol candidate](../../protocol/PQ_PAYMENT_V1.md), [protocol boundaries](../details/PROTOCOL_BOUNDARIES.md), [chain accounting](../details/CHAIN_ACCOUNTING.md) and [wallet recovery](../details/WALLET_RECOVERY.md).
- [MuHash fixed-root opening research](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md) and [three-way comparison spikes](UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md): analysis/experiments, not selection of a replacement.
- [Wallet recovery and capacity research](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md): the key-capacity concern is retained prior research, now checked alongside operation-journal capacity; it is not a newly discovered loss of funds.
- [Mining decentralization and pools](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md): existing RQ-18 evidence, no automatic implementation decision.
- [Decision impact and handoffs](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md): existing owners and independent work.

Update the [priority map](../PRIORITIES_AND_EVOLUTION.md) when a launch decision closes. Record the choice and evidence in its existing authoritative D-item/package rather than growing this dossier into a second decision register.
