# Qaspa — Stage B to Stage A Compatibility Contract

**Status:** Implementation and qualification plan. No runtime compatibility result is claimed.

**Parent:** [Product plan](QASPA_MVP.md). **Protocol work:** [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md). **Release evidence:** [Acceptance contract](MVP_ACCEPTANCE.md).

[Protocol boundary detail](details/PROTOCOL_BOUNDARIES.md) maps these invariants to actual validation callers, authoritative inputs, identifier/sighash dependencies and resource calculations. It is a design input to the planned single normative contract, not another wire specification.

## 1. Required outcome

Stage B launches usable transparent PQ payments. Its ordinary payment, change and mining-reward destinations use one reviewed compact PQ output and spend contract. The first Stage A release adds fresh private receive invoices through wallet and service behavior **over that exact released B contract**.

The intended user experience is an ordinary wallet update. Existing addresses, balances, transaction history and private keys remain usable. The user does not create a replacement wallet, convert coins, transfer every UTXO, claim a new token, or pay a migration transaction merely to enable invoices. The chain retains its genesis and asset. A full node reindex is not a default upgrade step when consensus, transaction encoding and indexed output types are unchanged.

This is a constraint to implement and demonstrate, not a present property of the repository. If an A proposal needs different consensus semantics or relay rules, it does not satisfy the first A release. Keep B usable, reduce A to the compatible invoice workflow, and track the incompatible feature as a separately scoped future protocol upgrade. Do not quietly change B's contract to rescue an A design after B has launched.

The accepted invoice path is interactive delivery of a one-time key-hash destination. It does not require an on-chain KEM discovery note, a permanent recipient identifier, an invoice-only output type or a new consensus rule enforcing one payment per invoice. Optional amount, expiry and labels belong to the invoice/wallet layer. The recipient public key is revealed when the output is spent; the payer only needs the destination commitment to create the output. See the [PR #19 design snapshot][src-spec].

## 2. Source baseline and actual gaps

The source-inspection baseline for this plan is `master` at **`66aef64f3830a4b5bdc5431bdf27c54f59c43fca`**; Phase 0 selects and records the actual integration/release baseline. PR #19 at `3696ea1683149d370ec1a84a90e84235a77f0592` is a design/PoC and hardening source, not proof of the final B contract. PR #18 is a separate upstream workstream, currently inspected at `637ac1dc971b67a5d8cc6205c9a091fc3aa175f2`; `5d69f4dda4e50a9b5aa02dc6814118d1461a4a5a` is the earlier snapshot. These are distinct refs; a PR's base is not evidence of the default branch head.

| Observed source behavior | Consequence for B and A |
|---|---|
| [Direct ML-DSA output construction][src-standard] places the 1,312-byte public key in a 1,316-byte script; [network params][src-params] currently limit the coinbase miner script to 150 bytes | The compact payment/reward output is B foundation work, even though invoices are deferred |
| [ML-DSA verification in txscript][src-vm] uses the generic signing hash; [sighash][src-sighash] and [hash domains][src-hashers] do not define the proposed Qaspa chain-bound transaction domain | Both stages need the same final chain/context-bound verifier from B |
| [Mempool policy][src-mempool] rejects nonstandard output classes and currently uses a 2,500-byte whole signature-script limit; PR #19 proposes an approximately 3,739-byte witness | B must already relay and mine the final compact spend. A must not need a later policy exception |
| [Script classification][src-class] uses explicit Borsh discriminants and recognizes specific versions/templates | Append or otherwise explicitly version new identifiers; never renumber existing serialized variants accidentally |
| [Transaction isolation validation][src-isolation] checks output counts, lengths and values, without the proposed strict-PQ output allowlist | Strict-PQ policy must be a consensus rule across payment and reward paths, not just a wallet default |
| [VM execution][src-vm] currently returns success for versions above its known script-version maximum; [classification][src-class] labels unknown versions nonstandard | Define and enforce rejection of unsupported spendable versions for the new Qaspa policy. Mempool rejection alone does not establish that property |
| [Address parsing][src-address] accepts `qaspa*` as aliases for inherited prefixes; [the current codec][src-codec] uses an eight-symbol checksum | Independent network binding and the accepted Bech32m encoding require deliberate implementation and compatibility vectors |
| [RPC messages][src-rpc] expose inherited network identifiers | Exact immutable chain identity and genesis verification must be part of the B client contract; a friendly network label is insufficient |
| [Transaction hashing][src-tx-hash] distinguishes transaction ID from full hash; [transaction objects][src-tx] cache their ID | Freeze which fields each identifier covers and preserve correct finalization. A transaction ID is not evidence that its current witness was verified |
| [UTXO-context validation][src-utxo] separates script verification from maturity, amounts, contextual mass and sequence checks, with explicit skip flags | Reusing a previous result requires a defined dependency/lifetime contract; a prior signature result does not establish current spendability |

## 3. Invariants carried across the release boundary

| ID | Invariant | Concrete qualification evidence |
|---|---|---|
| UC-01 | Same genesis, immutable Chain ID and asset | Before/after node identity manifest and genesis hash agree |
| UC-02 | Accepted monetary history, emission rules, supply accounting and previously declared history/pruning coverage remain unchanged | Existing UTXOs remain discoverable/spendable through the supported recovery source; promised historical coverage is preserved, and balance changes reconcile only to explicit test payments and fees |
| UC-03 | Every valid unspent B output remains spendable under its original authorization contract | A wallet spends populated B payment/change/reward UTXOs through unchanged released B nodes |
| UC-04 | A creates the same supported output/script class and witness grammar as B | A-generated transactions pass B consensus, B standardness and B mining without flags or patches |
| UC-05 | Invoice identity, labels, expiry and wallet ownership are absent from the required on-chain format | Serialized transaction and service-public-schema review against the frozen B contract |
| UC-06 | The chain-bound signing preimage, context, suite and hash construction remain unchanged | Shared reference vectors agree in B verification and A signing implementations |
| UC-07 | Existing key bytes, key identifiers and verified B recovery coverage are preserved | Restore a B covered-key backup after later receive/change/reward use; migration preserves its key inventory and funds |
| UC-08 | Every A invoice key has verified recovery coverage before exposure | Restore the covering batch backup and spend invoice outputs even if issuance metadata is newer; a backup predating key generation cannot recover those independent keys |
| UC-09 | A does not require a new node index or reinterpretation of historical scripts | Existing B node/indexer queries return the same output class and commitments for A payments |
| UC-10 | Unknown versions and unsupported networks do not silently select another contract | Negative parser, wallet, consensus and service qualification under the specified policy |
| UC-11 | Existing normal payment and reward behavior remains available after A | Mixed B/A wallet scenarios, reward maturity and post-upgrade ordinary payment tests |
| UC-12 | New privacy claims apply prospectively and conditionally | Product text and tests cover reuse, public invoice disclosure, public transaction edges and common-input linkage |
| UC-13 | Transaction ID, full-hash and witness interpretation remain the released B rules | Fixed serialization/identifier vectors and randomized-signing cases agree across node, wallet and services; retries do not create duplicate accounting |

Preserving funds does not mean accepting every historical development-network experiment in the public B network. B starts from the accepted fresh genesis. Before launch, classify the existing classical, generic-script and legacy ML-DSA code paths explicitly; unsupported legacy outputs must not enter B's monetary state. Once B is released, its valid UTXOs are part of the compatibility obligation.

## 4. The shared B output and spend contract

### 4.1 One contract, several uses

Use the same approved compact PQ destination and verifier for:

1. An ordinary B receive payment.
2. B change returned by the wallet.
3. A miner's declared reward destination and the accepted coinbase/reward outputs constructed from it.
4. A future A invoice payment and its ordinary change.

The contract is selected by explicit chain rules, output version/template and suite mapping. Wallet-local usage labels do not alter authorization, signature context, transaction fees or output interpretation. A fresh invoice key is an ordinary independently generated PQ key securing an ordinary supported output.

Do not add an invoice bit to every output, a recipient registry, a reusable master public key, an invoice-ID covenant, a special privacy asset or a new VM dispatch framework. A small explicit mapping for the released suite and output type is sufficient. Future protocol additions require explicit review rather than a generic plugin mechanism in consensus.

The current PR #19 candidate is a key-hash output of 37 bytes with a witness of approximately 3,739 bytes. These sizes depend on the exact commitment and opcode construction. They are **candidates**, not frozen constants. The public-key commitment, opcode/script version and address encoding must be settled together before the production format is implemented. A larger commitment must not be silently truncated to preserve an estimate.

### 4.2 Fields that Phase 0 must freeze

| Field or rule | Required definition | Why it must already exist in B |
|---|---|---|
| Chain identity | Exact immutable value, construction/commitment, network profile and genesis relationship | Avoid changing the signing identity when invoices arrive |
| PQ suite | Exact algorithm/parameter set, key encodings and validation behavior | Prevent address or witness reinterpretation |
| Commitment | Digest construction, length, input canonicalization and domain-separation decision | Same public key maps to the same destination in every component |
| Output | Exact bytes, version/template, canonical classifier and allowed use in rewards | Ordinary B and invoice A payments remain indistinguishable by output semantics |
| Address | Checksum algorithm, HRP, version/suite mapping, payload layout, size and canonical case/padding rules | An A destination can be supplied to a B sender as an ordinary supported address |
| Witness | Ordered items, encoding/push rules, signature type byte and exact limits | B nodes validate A spends without new policy |
| Signing | Transaction/input fields, chain/suite/version binding, domain tag, ML-DSA context, accepted sighash modes and deterministic verification | A wallet does not introduce a different verifier |
| Resource policy | Consensus and relay bounds, mass, sigop accounting, dust and fee estimation rules | Larger invoice-related transactions are not used to smuggle in a new relay profile |
| Consensus eligibility | Allowed spendable templates and explicit unsupported/unspendable cases | All spendable B funds meet the selected PQ policy |
| Serialization identifiers | Transaction, script, address, RPC and wallet enum mappings | Prevent native/WASM/service disagreement or accidental database reinterpretation |
| Transaction identity | Transaction-ID/full-hash field coverage, witness treatment, finalization and retry/accounting rules | Hedged signatures do not silently change payment identity or verification assumptions |

The planned normative artifact is `docs/protocol/PQ_PAYMENT_V1.md`; the planned shared corpus is `testing/fixtures/pq_payment_v1.json`, with a small schema/README. These are implementation deliverables, not files claimed to exist in this documentation change. Keep one authority for each rule and derive consumers/fixtures from it. Tests must independently check the resulting behavior; generating expected values with the same unchecked implementation is not independent evidence.

### 4.3 Strict-PQ enforcement boundaries

The allowlist must cover output creation, validation of spent UTXOs, reward payload parsing, construction of accepted reward outputs and full block acceptance. It must account for inherited direct-P2PK ML-DSA, Schnorr/ECDSA, generic ScriptHash, classical stealth, arbitrary scripts and unsupported versions. A generic script-hash commitment alone does not constrain the redeem script to PQ authorization. Write the rule in terms of actual output and authorization semantics, not a UI label or whether its amount happens to be positive.

| Record or path | B policy to make concrete in Phase 0 | Boundary that must agree |
|---|---|---|
| Ordinary spendable payment/change output | Only the frozen shared compact PQ contract; preserve baseline rejection of zero-valued outputs | Creation, populated-input validation, script execution and block acceptance |
| Miner payout destination and every accepted BlockDAG reward output | Same contract; normal reward amount/maturity rules still apply | Miner payload parser, reward construction and consensus acceptance |
| Inherited classical, generic-script and legacy ML-DSA path | Excluded from B spendable monetary eligibility; any retained development profile is explicit and separate | Production profile cannot inherit a development default or relay-only exemption |
| Genesis metadata/coinbase record that creates no output | Exact reproducible no-premine genesis construction, with no spendable allocation hidden in an exception | Genesis generation and initial-state/supply checks |
| Optional provably unspendable data output | Excluded unless an actual B requirement is recorded; any inclusion needs exact encoding and value/supply treatment | Transaction and block validation; no general arbitrary-script exception |
| Unknown version or ambiguous template | Rejected as spendable monetary semantics | Consensus as well as wallet/relay parsing |

The [inspected genesis builder][src-genesis] constructs a coinbase record with no inputs or outputs and a payload. This is evidence that genesis metadata and a spendable reward destination are different objects, not permission to bypass the new policy for arbitrary coinbase outputs. The final fresh genesis must retain the accepted no-premine property and explicitly account for its initial state.

Use one explicit policy definition consumed at the appropriate consensus boundaries. [The isolation validator][src-isolation] warns that activation-dependent checks belong in header-context validation; do not make a cached context-free result depend invisibly on DAA score. B's fresh-genesis policy and any retained development-network policy must be distinguishable. A developer override cannot be an implicit mainnet fallback.

If provably unspendable data outputs are retained, specify their exact permitted behavior and value/supply handling. They must not create a second arbitrary spend path. If no B use case needs them, exclude them from B rather than introducing a general data-output framework. The first A invoice flow does not need one.

### 4.4 Validation context, populated inputs and reused results

The protocol handoff must say which facts a check consumes and where they come from. Implement this through the existing validation layers; do not add a separate validation engine.

| Boundary | Required input and invariant | Reuse/revalidation rule |
|---|---|---|
| Context-free transaction validation | Canonical transaction bytes and fixed rules of the selected network profile | A cached result must not silently depend on a changing DAA score or activation state |
| Header/acceptance context | Correct candidate-block or virtual context for finality and any applicable contextual rule | Re-evaluate when relevant context changes; do not put a future activation condition in a context-free cache |
| Populated-input validation | Actual referenced UTXO entries from the node's applicable consensus state, including script, amount, coinbase status and DAA information | Missing/spent inputs, changed accepted state, maturity and sequence eligibility must be resolved before acceptance; wallet annotations are not authoritative UTXOs |
| Cryptographic verification | Canonical key, signature, signing message, suite and fixed context for that input | Reuse only for identical verification inputs under the same rules. A transaction ID alone is insufficient |
| Relay and block-template selection | Actual supported input class, complete required prevout data, applicable fee/resource policy and admissibility | Reconcile after missing-input resolution or relevant state/policy changes; an earlier relay result is not permanent mining eligibility |
| Wallet signing | Consistent transaction draft and populated-prevout snapshot, with confirmed destinations, amounts, fee and chain | Material draft changes return through estimation/confirmation/signing as required; do not reuse stale preimages or a cached ID after changing covered fields |

[The UTXO validator][src-utxo] distinguishes `Full`, `SkipScriptChecks` and `SkipMassCheck`. Phase 0 must trace their callers at the selected implementation baseline and document the conditions justifying each optimization. This is not a claim that the existing call sites are incorrect; the new PQ checks must remain sound through them. Reorg/acceptance changes can invalidate spendability without changing a signature's mathematical validity.

[Sighash reused values][src-sighash] cache transaction-derived subhashes, and [the transaction type][src-tx] caches its ID. Bind their lifetime to the immutable transaction data they actually cover and recompute affected values after mutation. Do not add Chain ID to an unrelated partial-hash cache merely as decoration; ensure the final signed message binds it and no complete verification result crosses incompatible contracts. The inspected [ML-DSA VM path][src-vm] verifies directly, while the existing signature-cache type holds classical key/signature types. A new PQ signature cache is optional performance work only if measurements justify it, with an explicit bounded key/value contract and equivalent cached/fresh results.

## 5. Address, parser and signing compatibility

### 5.1 Resolve the digest/encoding conflict before coding the public interface

The accepted address direction is a compact Bech32m destination with invoice metadata in a separate format. The current [Qaspa address codec][src-codec] is not already that wire format. A string prefix replacement does not perform the conversion.

[BIP 173][src-bip173] limits the generic encoding to 90 characters, and [BIP 350][src-bip350] changes the checksum while retaining the other encoding properties. A raw 64-byte commitment alone requires 103 base32 symbols, before HRP, separator, version and checksum, so it cannot fit standard Bech32m. Packing a full 32-byte Chain ID together with a 32-byte commitment has the same problem. This arithmetic is a design constraint, not a reason to weaken the reviewed commitment.

Phase 0 must produce one consistent combination. If the reviewed 32-byte commitment meets the chosen security target, preserve the accepted compact encoding and freeze the exact payload/version mapping. If the review requires a larger commitment, resolve the concrete address-format/security tradeoff before genesis; do not quietly extend the maximum, call an incompatible codec standard Bech32m, or hash/truncate the commitment again without analysis.

An exact configured HRP-to-network mapping can keep the raw address compact. It is a configuration binding, **not cryptographic chain authentication**. The wallet must also verify the intended Chain ID/genesis through its configured trust model, and the signed preimage must contain the immutable Chain ID. The expected identity comes from the selected trusted release/configuration; it must not be learned by automatically accepting whichever identity the connected RPC advertises. An ambiguous HRP, unsupported custom network or conflicting mapping fails closed. A custom network cannot silently inherit the production identity because its display prefix matches. This needs an explicit configuration check, not a new identity-discovery service or PKI.

Matching RPC identity fields does not authenticate a dishonest endpoint or prove its reported UTXOs, maturity, acceptance or history. Online clients use the declared trusted own-node/approved-RPC transport model; offline signers have explicit trusted coordinator/prevout assumptions. Recheck identity, readiness and coverage on source changes, while preserving this limitation. No light-client proof system is implied by these checks.

The generic Bech32m codec specification does not imply that Qaspa adopts Bitcoin's SegWit witness-program semantics. Qaspa's application payload, supported versions and output mapping require their own explicit contract.

### 5.2 Cross-language requirements

The same corpus must cover Rust core/CLI, WASM/JavaScript bindings and each service that actually parses or constructs destinations. A read-only service may display opaque validated destinations; it should not gain a second independent payment-construction implementation unnecessarily.

Required cases include valid round trips, exact payload length, suite/version mapping, canonical padding, mixed case, checksum variant, wrong HRP/network, unknown versions, empty/truncated/oversized input, and byte-preserving address-to-script-to-address conversion. Verify release-mode constructors as well as public decoders: [the current address constructor][src-address] contains debug assertions that are not a substitute for a fallible public boundary.

Do not infer a transaction's spend type from its string label. Read the populated UTXO's actual script and approved version, validate the revealed public key's canonical encoding, recompute its commitment and use the specified verifier. The node, wallet and indexer must agree on that mapping.

Append explicitly assigned serialized enum variants or introduce a documented versioned envelope. Existing [ScriptClass Borsh discriminants][src-class] must not shift as a side effect of inserting a new variant. An internal Rust enum name is not a protocol version.

### 5.3 Offline signing, PSKT and hardware support

If offline signing or [PSKT][src-pskt] is enabled for B, its transaction bundle must carry the exact chain/suite/output/signing-version context, populated prevout data needed for signing, amounts, destinations, change classification and fees. The signer must verify the expected chain identity from trusted configuration, recompute the canonical preimage, and reject missing or conflicting fields. A remote RPC's self-reported label is not sufficient. Define which information is verified offline and which depends on the user's trusted node or coordinator.

Use the same consensus signer/serializer contract in normal and offline flows. Unknown fields that affect authorization or meaning cannot be ignored. Define the treatment of unknown optional display metadata separately. No alternate empty-context or classical signing fallback is permitted because a device cannot support the final suite.

Hardware-wallet and airgap UI support are optional unless included in the selected B release profile. If unsupported, say so before a user moves funds or starts signing. Do not expand B into a new hardware integration project solely to reserve future compatibility. A supported signer must pass the actual suite/size/context vectors; generic device or PSKT support is not evidence of PQ support.

### 5.4 Deterministic verification and transaction identity

Production hedged signing uses approved randomness; consensus verification must be deterministic for the same public inputs on every supported target. A verifier must not depend on wallet RNG availability, local clock, invoice status or a service response. Freeze the exact accepted sighash modes for the B verifier and the smaller set, if any, that the B wallet produces. Each accepted mode needs its own binding definition and vectors. Add no extra mode solely to anticipate a future application.

Hedging and RNG assurance are requirements for the official signer and its supported-platform qualification; the signature alone does not prove them to consensus. Specify the actual ML-DSA interface and application-message construction rather than treating an application digest passed to ordinary signing as automatically equivalent to standardized HashML-DSA. The detailed crypto/API closure is in [protocol boundaries](details/PROTOCOL_BOUNDARIES.md#6-crypto-dependency-and-platform-assurance).

At the inspected baseline, [non-coinbase transaction ID][src-tx-hash] excludes signature-script bytes, sigop counts and the mass commitment, while full transaction hashing includes the applicable serialized fields. Coinbase handling is defined separately. Phase 0 must reconcile and freeze this behavior against the selected upstream baseline rather than redesign identity as an incidental PQ change. The first A release preserves the resulting B rules.

Consequently, two valid hedged signatures over an otherwise unchanged payment may produce different witness/full-hash bytes while retaining its non-coinbase transaction ID. Verify each actual witness, track accepted effects by the canonical transaction/outpoint rules, and reconcile an uncertain broadcast before creating another payment. Fixed identifier fixtures, valid randomized-signing cases and cached-versus-fresh verification agreement belong to qualification. Byte-identical live signatures are not a success condition.

## 6. Wallet data and backup migration

**13 December owner amendment:** [root wallet before Mainnet](execution/PQ_ROOT_WALLET_PLAN.md) is a wallet-local compatible addition. Independent-batch rules below remain for Testnet/legacy; root profiles use explicitly qualified coverage and restore semantics. Preserve old keys/backups/original operations and output meanings; no first-A consensus change or assertion of root-only private-invoice freshness.

### 6.1 Minimal foundation in B

B already requires durable encrypted key storage, a shared inventory of recovery-covered independent payment keys, UTXO ownership matching and working backup/restore. Reuse the [existing wallet storage boundary][src-storage] and implement the missing guarantees there. Do not create a second database solely for A.

Define a small versioned key record with sufficient information to locate the encrypted secret, identify its canonical public key/commitment and suite, bind it to the expected chain/account, and recover its funds. Exact field names and layout belong to the wallet implementation. Distinguish secret material from a public watch-only record. Persist any key and required recovery metadata before displaying its destination. A key handle or invoice label must not become an on-chain field.

Phase 1 provides one bounded inventory of independently random keys for B receive, change and reward destinations. Generate and durably encrypt a batch, create and verify its recovery copy through the configured backup path, then allocate unused covered keys. Persist allocation state before exposure or transaction use. A consumes the same allocation/coverage primitive and adds invoice metadata; it does not introduce the fundamental backup mechanism.

This closes the ordinary B failure case in which a valid backup predates a payment's new change key. The covering backup already contains the batch keys before they are used, so it can recover subsequent payments even when local usage records are newer. A backup taken before those keys were generated still cannot recover them. A static seed is not a substitute for the accepted independent-key inventory.

Refill and acknowledge backup coverage in bounded batches; do not require a manual backup after each payment. If no covered unused key is available and replenishment/backup fails, stop new-address issuance and any send needing a fresh uncovered change destination. Existing key ownership, monitoring, valid UTXOs and recovery remain intact. Operations needing no new key may continue; do not promise that every send can proceed or silently relax coverage.

Restore must retain and scan the entire covered inventory, including keys whose usage journal is stale or absent. Retire uncertain restored inventory from fresh allocation rather than infer from zero chain activity that a key was never exposed. Continue receiving/spending on those retained keys; replenish a new covered batch for new allocations. No distributed allocation service is required for the supported single-writer profile.

Existing verified coverage can serve A when it includes the intended unused keys and required chain/suite recovery metadata. Do not require a redundant backup merely because a covered key is now assigned invoice purpose. Additional keys need additional verified coverage. Preserve B key bytes and any recorded derivation identifiers; never reinterpret an old seed using a later default.

### 6.2 A's additional local state

Add invoice ID, destination reference, optional amount/expiry/label and issuance/payment/reuse state as local or private service metadata associated with existing key records. A local invoice ID is not required in transaction bytes. Derive payment state from canonical outpoints and acceptance/reorg information; do not treat a wallet label as consensus truth.

If the persisted representation actually changes, use one explicit schema migration or an additive versioned record change, according to the storage format. Do not manufacture a structural migration when the existing supported format already carries the required metadata. Any change must preserve the encrypted B key inventory and be restart-safe. Make a recoverable local backup or journal checkpoint before replacing authoritative data. Validate the new representation before committing it; interrupted writes must leave at least one usable version. Persist/fsync requirements depend on the actual filesystem and storage implementation and must be tested at the boundary, not merely stated in a UI message.

An ordinary local save does not prove that an independent backup device or remote backup has received the new keys. The invoice-export contract must distinguish durable local storage from the configured recovery copy, report actual backup state, and follow the selected backup policy. Never assert that a B seed or an older file contains future independently generated invoice keys.

### 6.3 User-visible behavior

| Situation | Required behavior |
|---|---|
| Update B wallet to A | Open the same wallet, preserve balance/history/keys, migrate local metadata if needed, then offer invoice receiving |
| Continue using a B address | Receive and spend normally under its original contract; do not revoke it merely because invoices exist |
| Send old B funds after update | Spend them directly; no forced preliminary sweep or conversion |
| Restore a B backup in A software | Recover the B keys it contains and rescan the corresponding funds; state its creation boundary |
| Restore new A invoice funds | Use the verified backup covering those keys; it may predate invoice issuance, so labels or issuance state may need reconciliation |
| Covered inventory exhausted and backup refill fails | Stop new key exposure and sends requiring uncovered change; preserve existing keys, monitoring and recoverability |
| Attempt unsupported downgrade | Stop before modifying the wallet; explain which preserved copy/software can open it |
| A invoice feature fails while B payment support remains sound | Disable the invoice workflow and preserve keys/payments; do not erase invoice keys to roll back the UI |

Do not silently roll back to a pre-upgrade wallet after A has issued new keys: that older copy cannot recover them. If a downgrade path is supported, it must preserve access to all new secret records or retain a separate recoverable A copy. A local metadata rescan may be necessary to rebuild invoice status, but this is different from forcing all users to rebuild the node chain database.

## 7. Component compatibility matrix

| Component combination | First A requirement | Evidence |
|---|---|---|
| Unmodified released B node + A wallet | Accept, relay, mine and validate A payments/spends using B's ordinary policy | Preserved B binary checksum, exact launch flags, transaction IDs, mempool/block/UTXO evidence |
| B wallet sender + A recipient | Payer can send to the extracted ordinary B-compatible destination; amount/network are shown explicitly | Address-only payment on B wallet reaches the fresh A key |
| A wallet sender + B recipient | Normal B payment still works | Direct payment/change/spend after upgrade |
| B node/miner + A wallet holding old rewards | Mature B rewards remain spendable | Pre-upgrade reward outpoint spent after upgrade; maturity unchanged |
| Existing B indexer/API/explorer + A output | Same output class, amount and acceptance state; no mandatory historical reinterpretation | Node/DB/API/browser agreement without a new output decoder |
| A invoice-aware service + B network | Private invoice state supplements ordinary transaction data | No public ownership/label leakage in ordinary explorer responses |
| B-format backup + A software | Recovers the contained B key inventory | Clean-directory restore and spend |
| A-format backup + supported A software | Recovers the B/A keys actually included in its verified coverage | Restore, rescan, reorg and spend for the covered populations; later keys and missing journals remain explicitly outside coverage |

A backup's format version does not prove that it contains every later key, invoice record or outgoing transaction journal. Verify its actual key-set/chain/suite contents and report funds-key coverage separately from metadata and pending-operation coverage.

A B sender need not understand the new invoice envelope to pay its ordinary destination. The receiving wallet can provide a compatible address-only form when the exact network is unambiguous. Optional invoice amount and expiry are not magically enforced by such a sender; the UI must make this limitation visible. If address-only network binding is ambiguous, do not offer that fallback.

Existing explorers should not need private invoice labels, recipient names or secret keys. The A wallet can match its own stored commitments locally or through the existing destination-query interface, with documented metadata leakage to the queried service. No new network-wide discovery protocol is required for this first invoice mode.

## 8. Qualification plan for the first A release

### UC-Q1 — Preserve the released B test deployment

Record the exact B node, wallet, miner/bridge and participating indexer/API artifacts and checksums, network profile, genesis, Chain ID, normal policy, launch flags and relevant database versions. Use a dedicated populated qualification network with test keys and test funds. Its history must predate the A software under test. Rebuilding B with A source changes or starting a new genesis cannot demonstrate this upgrade.

### UC-Q2 — Populate representative B state

Create and verify a B batch backup first. Then allocate covered keys for new receive, change and mature/immature reward outputs; record owners, outpoints, expected balances and key inventory. Simulate loss of the local wallet and restore the pre-use covering backup to recover/spend those later outputs. Include multiple inputs, supported transaction shapes and a restart/recovery cycle. Preserve artifacts so the same compatibility checks can be repeated against another A candidate.

### UC-Q3 — Upgrade the wallet without upgrading B nodes

Install A software against the existing wallet and B network. Verify identity before signing. Exercise interrupted/retried migration, existing B address receiving, spending B UTXOs and restoring a B backup. There must be no automatic coin movement, hidden fee, new asset or reset of accepted history.

### UC-Q4 — Exercise A behavior over B policy

Allocate unused recovery-covered independent keys for invoices, persist issuance state, export private invoices and pay them. The unchanged B nodes must admit and relay the payments and later spends under ordinary policy. Mine them with the B mining stack, verify accepted UTXOs, then repeat with change/multiple inputs, restart and controlled reorg. Include an ordinary B sender paying the extracted destination and an A sender paying an ordinary B address.

Do not compare freshly randomized signatures for byte equality. Compare the canonical field/serialization rules and preimage bytes for fixed fixtures, and verify that each valid signature is accepted by the B verifier. Test-only known-answer signatures can have fixed expected bytes; production hedged signing must retain its approved randomness behavior.

Check that transaction ID/full-hash handling and duplicate-event accounting follow the same B rules. Compare fresh validation with every actually used optimized path. After the controlled acceptance/reorg change, reconcile UTXOs and re-evaluate relevant maturity, finality, sequence and admission conditions; a successful earlier signature check must not be presented as proof of current spendability. These are defensive scenarios against the frozen contract, not a request to construct exploitation payloads.

### UC-Q5 — Verify recovery boundaries

Restore the covering B/A batch backups on a clean directory and spend both old B funds and new invoice funds, including payments made after the backup. Recover late payments to unpaid pre-restore invoices while retiring uncertain restored inventory from fresh issuance. Demonstrate that a backup predating an independently generated key cannot recover it. Exercise wrong password, corrupted data, interrupted backup, exhausted inventory, reused invoice, duplicate payment and reorg handling while preserving previous keys and valid UTXOs. Record whether downgrade is supported; test that unsupported readers fail before writes.

### UC-Q6 — Verify service and privacy boundaries

The existing indexed B output type must display A amounts/transactions correctly. Confirm that required A changes are private metadata or optional application behavior, not a new transaction parser. Review public responses/logs for unnecessary invoice-to-identity linkage. Document the continuing visibility of amounts, graph, old-to-new transfers and co-spent inputs; no retrospective anonymity claim is accepted.

### UC-Q7 — Classify the result and release

For each UC invariant, attach exact artifact/SHA, command or scenario, outcome, logs and remaining gaps. A blocked prerequisite is not PASS. If a B node rejects an otherwise intended A transaction because the design changed its contract or policy, record the incompatible field and return A to the B-compatible path. Do not change B node flags and call the result wallet-only.

The first A release passes only after the unchanged-node requirement and applicable G6/shared acceptance gates succeed. A pure display/API bug may require a service update; state its minimum version and migration separately. A changed consensus or relay contract belongs to future protocol scope and does not satisfy this release target.

## 9. Failure and rollback behavior

### 9.1 The public-funds boundary

| Lifecycle state | What may change | Required boundary |
|---|---|---|
| Private implementation/qualification network with disposable test funds | Contract candidates and generated genesis may change while closing evidence | Record a new candidate/profile, invalidate affected results and identify any reset; do not claim a reset demonstrated an in-place upgrade |
| Explicitly resettable demonstration testnet | Only resets allowed by its published test-fund/reset policy | A new network instance has an explicit identity/profile; retained clients must not silently sign under an old instance's assumptions |
| Public B monetary network | Compatible fixes and normal software deployment under the released contract | Its genesis, Chain ID, asset history and valid UTXOs are no longer disposable. Replacing them is a separate network/protocol decision, not rollback |
| First A on released B | Invoice application behavior and necessary compatible wallet/service updates | No alteration of B consensus or normal relay rules; old B binaries remain the compatibility witness |

Once public B funds exist, an implementation defect does not authorize erasing accepted monetary state, repurposing its Chain ID, restoring an old node database as the canonical chain, or treating a new genesis as the same asset. A compatible repair should preserve those obligations. A defect that genuinely requires changed consensus enters a separately reviewed protocol-upgrade process with explicit old-node, activation and funds implications; this plan does not prebuild that process or count it as first A.

An operator may disable a faulty wallet feature or stop issuing new destinations while preserving access to existing keys. Such an action does not recall already distributed invoices or revoke their valid destinations, and it does not guarantee control of the rest of the network. Keep observing/reconciling valid payments, including late ones, during recovery.

### 9.2 Local failure handling

| Failure | Immediate safe behavior | What may be retried |
|---|---|---|
| Incorrect node/chain identity | Stop signing and invoice export for that connection | Reconnect to an explicitly configured matching network |
| Interrupted schema migration | Open verified original or completed new wallet state; retain diagnostics | Idempotent migration after integrity check |
| New key saved locally but recovery copy not confirmed | Keep it unavailable for exposure/change/reward/invoice use; retain existing keys and report actual coverage | Backup completion without generating a replacement key accidentally |
| Covered unused inventory exhausted | Block new key allocation and sends needing uncovered change; retain existing ownership and monitoring | Verified batch refill, then the original requested operation |
| Same committed invoice exported again for the same request | Return the same persisted invoice bytes and current local status; an export retry is not inherently another payment or destination-reuse event | Retry the original export without allocating a new key or changing terms |
| Destination reused for another request or receives repeated payments | Surface the actual reuse/privacy consequence; continue tracking every valid UTXO under that key | A fresh invoice for a new logical request, without deleting the earlier key or its receipts |
| Payment broadcast result uncertain | Reconcile the original persisted transaction identity/outpoints and preserve its signed bytes and reservations | Reconcile or rebroadcast those original bytes when appropriate; never automatically rebuild or re-sign the intent as another payment |
| A application bug after keys were issued | Preserve current encrypted keys and disable the affected feature | Repair or recovery using a copy containing all issued keys |
| A needs different transaction semantics | Keep B operational; remove that change from first A | Separately reviewed future protocol proposal |

Rollback is a recovery procedure, not permission to erase newer key state. Changes to keys, balances and accepted history require explicit test accounting and cannot be hidden by reinstalling a clean wallet.

If restoration recovered keys but not the later outgoing transaction journal, report that limitation. Do not reconstruct or resubmit a missing payment intent from guesses. A different transaction requires a fresh explicit confirmation with the unresolved earlier submission disclosed, following the shared wallet procedure.

## 10. Meaningful architecture alternatives

Scores are subjective planning judgments from 1–10, not measured security guarantees. Reliability assumes correct implementation and the required review; confidence measures the recommendation at the inspected source baseline.

| Approach | Reliability | Confidence | Complexity | Assessment |
|---|---:|---:|---:|---|
| Shared compact PQ contract in B; A adds private invoice behavior | 9 | 8 | 7 | Recommended and aligned with the accepted sequence; first A must prove unchanged-node compatibility |
| Ship a different B output, introduce compact invoice output later | 7 | 8 | 9 | Adds a second format, wallet paths and possibly network activation; no demonstrated saving for PQ rewards |
| Build a general future-suite/output/plugin framework now | 6 | 7 | 10 | Unnecessary abstraction and consensus surface for one released suite; defer until a concrete second contract exists |

The shared output/signer/relay/storage implementation is counted **once in Phase 1**, not again as an A subsystem. Phase 0 owns the specification and vector definitions. The later A phase owns only invoice metadata/workflow, its necessary wallet migration and the compatibility qualification above. This document introduces no additional production LOC budget. Reuse the relevant phase estimates and record any newly discovered incompatible requirement explicitly before changing them.

## 11. Implementation handoff checklist

Before B implementation starts, Phase 0 must resolve the deterministic contract decisions in its task list and identify measured parameters whose final values require Phase 1 evidence. Before public B release, every consensus/encoding/resource value is frozen and tested; “we will choose it in A” is not an acceptable shared-contract status.

Before A implementation expands beyond the minimal invoice workflow, demonstrate with a small test builder that fresh independently generated destinations and their spends use the released B contract. Do not require the full A privacy product before B; the B foundation can be qualified with ordinary payments to multiple fresh keys.

The handoff records the canonical spec/corpus revision, owning implementation phase, exact source baseline, accepted choices and remaining evidence. Merge and public-launch decisions follow the established repository/product process.

For each shared-contract change before B release, use [Phase 0's change-impact rules](phases/PHASE_0_PROTOCOL_FREEZE.md#8-contract-change-and-requalification-rules): name the changed fields, affected consumers and evidence to repeat. A review or PASS attached to another contract revision does not transfer automatically. After public B release, a changed authorization, address interpretation, witness grammar or relay requirement cannot be relabelled a compatible first A improvement.

The receiving owner acknowledges the actual spec/corpus revision and unresolved measurement entries, implements only the settled slice, and returns reproducible results against that revision. This is a small handoff record in existing PR/spec evidence, not a new coordination service. Detailed parallel ownership belongs to the [team execution plan](TEAM_EXECUTION.md); release outcomes remain in the [qualification matrix](QUALIFICATION_PLAN.md).

[src-spec]: https://github.com/qaspa-org/qaspa/blob/3696ea1683149d370ec1a84a90e84235a77f0592/docs/plans/PQ_STEALTH_RECEIVE_V1.md
[src-standard]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/txscript/src/standard.rs
[src-params]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/config/params.rs
[src-vm]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/txscript/src/lib.rs
[src-sighash]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/hashing/sighash.rs
[src-hashers]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/hashes/src/hashers.rs
[src-mempool]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/mining/src/mempool/check_transaction_standard.rs
[src-class]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/txscript/src/script_class.rs
[src-isolation]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs
[src-address]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/addresses/src/lib.rs
[src-codec]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/addresses/src/bech32.rs
[src-rpc]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/rpc/core/src/model/message.rs
[src-storage]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/mod.rs
[src-pskt]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/pskt/src/lib.rs
[src-tx-hash]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/hashing/tx.rs
[src-tx]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/tx.rs
[src-utxo]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs
[src-genesis]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/config/genesis.rs
[src-bip173]: https://bips.dev/173/
[src-bip350]: https://bips.dev/350/
