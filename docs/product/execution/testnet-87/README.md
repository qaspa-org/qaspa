# Start here · ML-DSA-87 and QuHash execution instructions

[Owner direction](../../OPEN_DECISIONS.md#public-testnet-amendment-of-26-december-2026) · [Overall plan and budget](../TESTNET_87_QUHASH.md) · [90-file transfer inventory](../TESTNET_QUHASH_PORT.md#8-reproducible-donor-inventory) · [Launch checklist](../../LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet)

**Use this page to assign one piece of work, check its dependencies and review its result.** The 13 linked instructions describe future changes. Nothing in this directory implements a protocol, creates a network, freezes a number, closes a gate or authorizes deployment. Paths inside code spans are repository-relative unless introduced as donor paths. Shell examples run from the Qaspa root unless the card says otherwise. They are inspection commands or future tests, never past results.

The first public Testnet has **one** trusted profile with **one ML-DSA-87 signature per input** and **one QuHash state commitment from fresh genesis**. Existing Devnet1 and Testnet2 keep 44 and MuHash. Keep their keys, receipts, fixtures, ABI and directory meanings. Preserve the historical signed payload contract wherever it already applies. No live migration, simultaneous competing public histories, operator algorithm switch, Mainnet state choice or monetary carry-over. A future faster signer needs its own reviewed upgrade path under D19. A new signing default cannot change the authorization of an existing unspent output.

## First 30 minutes of an implementation assignment

1. Read the repository instructions and current [status](../../STATUS.md), [MVP](../../QASPA_MVP.md), [launch requirements](../../LAUNCH_READINESS_CHECKLIST.md), [decisions](../../DECISION_REGISTER.md), [owner choices](../../OPEN_DECISIONS.md), [risks](../../RISK_REGISTER.md) and [research index](../../research/README.md). Read the relevant phase for [protocol](../../phases/PHASE_0_PROTOCOL_FREEZE.md), [wallet](../../phases/PHASE_1_PQ_WALLET.md), [mining/network](../../phases/PHASE_2_MINING_NETWORK.md) or [Services](../../phases/PHASE_3_SERVICES_RELEASE.md). A historical research recommendation does not change the selected contract.
2. Perform [source intake](#source-intake) even if an earlier task recorded a green build. Identify which changes have actually landed. Work in a clean task-owned checkout. If another task owns a shared file, agree on one writer and document the handoff before editing.
3. Select **one row** in [execution order](#execution-order). Read the linked card and the exit criteria of its prerequisites. Write down the input revisions and exact allowed paths. If only part of a prerequisite exists, do only the independent work identified there.
4. Run an existing relevant positive control. List its tests and count matches. Save baseline fixture digests. Reproduce the missing behavior with a small new case. Distinguish an expected missing assertion from a broken checkout, dependency or runner. Where a new type does not yet exist, first make a minimal compilable contract and test that boundary.
5. Keep the candidate unavailable to ordinary startup while prerequisites are incomplete. Implement a single vertical change. Run its positive, negative, legacy and reopen/retry cases as applicable. Inspect the actual diff, not only green checks. Hand off the [receipt](#handoff-and-review) with all unsupported claims named.

## Source intake

Use a separate local read-only checkout of the original Rusty Kaspa release `v2.3.0-tn14.1` with the four-commit history available. Set `DONOR` to its absolute root. Set `TARGET` to the clean Qaspa checkout being compared. Never use the same directory for both. Do not add the original repository as a publishing destination. Keep only plain source SHAs and paths in Qaspa collaboration records. No upstream notifications, mentions, issues, PRs, comments or cross-repository references.

```sh
git status --short --branch
git rev-parse HEAD 'HEAD^{tree}'
git ls-remote origin refs/heads/master
gh pr view 304 --repo qaspa-org/qaspa --json state,baseRefName,headRefOid,mergeCommit
git -C "$TARGET" rev-parse HEAD
git -C "$TARGET" status --short
git -C "$DONOR" rev-parse 'v2.3.0-tn14.1^{commit}'
QBASE=045eb46a470612b87fe80cb1b0cbbd5b54763614
QTIP=08c686251478ae7523ed8b6d5c994fa3eecf3c54
RELEASE=e14645cb9ff99d0d01ad10f3ac5833a7791ee2ff
git -C "$DONOR" merge-base --is-ancestor "$QTIP" "$RELEASE"
git -C "$DONOR" log --reverse --format='%H %s' "$QBASE..$QTIP"
git -C "$DONOR" diff --shortstat "$QBASE" "$QTIP"
git -C "$DONOR" diff --name-status "$QBASE" "$QTIP"
git -C "$DONOR" diff --name-only "$QTIP" "$RELEASE"
git diff --stat 4f119ef7656389c36c768b7f0d12c69f07b0d431 HEAD -- consensus crypto database protocol kaspad mining rpc wallet services testing
git ls-files -- testing/fixtures | grep -E 'pq_(address|payment|genesis|root|startup|mining)'
```

- Require the resolved release SHA above and the four exact commits in the [transfer guide](../TESTNET_QUHASH_PORT.md#1-source-and-scope). Inspect later fixes separately. Use `git -C "$DONOR" show "$QTIP:path/from/inventory"` with an actual inventory path. The final tree contains the bucket fix. The full release contains unrelated changes. Never transplant its lockfile, network, genesis, seeds, signing rules, fork activation or skipped-work fixtures.
- On `4f119ef7656389c36c768b7f0d12c69f07b0d431` the series has 90 paths and +8,207/−539 lines. Run the inventory's per-file dry run. Expect 33 new, 9 clean, 45 needing adaptation and 3 missing existing paths. These classes describe text applicability only. The planning revision `622d3c1548cd2621ffe3a916c630d7afc36c1943` changed documentation only, so both source references in the cards describe the same code.
- On a later target compare the changed files against the 90 paths and the caller lists in each card. Keep a per-file disposition with source, local path, kept behavior, omitted dependencies and test. A changed result requires reconciliation. A local file appearing where the donor added one requires a manual comparison.
- At the last planning check Qaspa #304 was open at `43ecf4455763b923ee7a6400f368868bc253fe37`. Check its actual state, final tree and any replacement work. Pay particular attention to factory/staging, API, virtual state, pruning, IBD and index reset. Never overlay a stale patch over a newer integrity fix.
- Record OS, Rust/Cargo, supported compiler floor, CLI target, lockfile, build features and actual dependency versions. The donor declares Rust 1.95 and this Qaspa baseline 1.88. A successful build on a newer compiler alone does not resolve that difference. Test the declared floor or obtain a reviewed floor change. Apply the same discipline to non-Rust toolchains where used.

## Execution order

**If one engineer does everything**, follow this order from top to bottom. For separate engineers only the independent branches below may overlap. A card title names its responsibility, not a PR or new gate. Where a project decision blocks production wiring, continue on historical fixtures, independent references or isolated tests. Never create a placeholder-enabled runtime to demonstrate progress.

| Step | Read and perform | What must already exist | Exit artifact before the next dependent edit |
|---|---|---|---|
| 0 | Source intake above and [I0](I-identity.md) | Authorized task, exact trees | Baseline receipts, owner decisions, unresolved values and file ownership recorded |
| 1 | [Q1 primitives](Q1-primitives.md) | Final donor tree and local record review | Byte-by-byte record, cursor, frame and empty hash vectors, compiler/dependency disposition |
| 2 | [I1–I2 identity](I-identity.md) and [C1 declarations](C1-C3-signing.md) | I0 approval for affected fields and Q1 initial root | Independent genesis and address bytes, closed profile mapping and explicit payment context. Test-only access until integration |
| 3 | [C2–C3 signing and validation](C1-C3-signing.md) | Reviewed C1 contract | Actual 87 key, witness, message, both VM routes and unchanged 44 cases |
| 4 | [C4–C5 admission](C4-C6-admission.md) | Real witness/verifier | Exact resource and refusal examples, signed fixture, corpus and calibration. C6 waits for a node |
| 5 | [Q2a storage primitives](Q2-storage.md) | Q1, approved local encoding choices for persisted fixtures | Codec, minimal family support, ordered iteration and failure-atomic store tests |
| 6 | [I3 startup guards](I-identity.md) and [Q2b node storage](Q2-storage.md) | I2 and Q2a | Marker before any mutation, isolated fresh stores, legacy reopen, failure and interrupted-open evidence |
| 7 | [Q3 virtual and DAG](Q3-virtual.md) | Q1–Q2 and approved profile-selected header rules | Independent replay agrees after acceptance, template, detach, replacement, failed write and restart |
| 8 | [Q4a local export](Q4-recovery.md) | Q3 stable state | Validated retained point, independent ordered snapshot, bounded export, malformed fixture refusal |
| 9 | [Q4b local import](Q4-recovery.md) | Verified export, Q2 reopen, agreed index result plumbing | Interrupted/resumed import, durable verification, published generation and reset on installed instance |
| 10 | [Q5 transport](Q5-wire.md) | Q4 API and approved peer contract | Positive and negative message vectors and two actual IBD routes. No missing-support fallback |
| 11 | [I4–I5 reports and identity](I-identity.md), then [C6 payment](C4-C6-admission.md) | Full private node path C1–C5 and Q1–Q5 | Verified tuple, executable reports, actual admission, peer relay, rejection and recovered spend |
| 12 | [Q6 short daemon tests](Q6-qualification.md) | Q5, I, C6 | Two observed sync modes, peer failure/retry, index, next template and real alternate tip |
| 13 | [W0–W6 wallet](W-wallet.md), [N0–N8 mining](N-mining.md), [S0–S5 consumers](S-services.md) | Signed fixtures and reports for isolated tests, working private node for real use | Tested producers, consumers and covered H2 payout. Keep H3 funding out of W's preparatory work |
| 14 | [E0–E2 build](E-release.md), [N9 H3](N-mining.md), [W7–W8 H4](W-wallet.md), [S6 H5](S-services.md) | Combined source and same-source H2 | Provenance-checked package, reward, restored payment, supplement and matching projections |
| 15 | [Q6 full-depth and capacity](Q6-qualification.md), [E3–E5 operations](E-release.md) | Verified source, sufficient real history, authorized rehearsal | Measured workload, two protected archives, operator and non-author reports, scope gaps and owner decision packet |

**Independent work.** Start C1 framing review and Q1 source comparison together. Q2a can follow Q1 during C2–C5. Prepare identity negatives, W/S parsers and N payout cases on agreed public fixtures while transport is unfinished. Keep final tests on a single reviewed source. Start real-history planning at step 0. Once the profile works, arrange the permitted long-running rehearsal early. A genuine history cannot be manufactured in a short CI slot.

**Resolve the startup dependency explicitly.** Split I into the reviewed local row and test-only builders, guard logic, and final private executable wiring. I3 may validate a supplied row before a public CLI exists. I4 producers can be tested in memory early. C6/Q6 use the complete integrated node. Public rollout is a separate owner decision. If steps 2 or 6 need one atomic compile unit, move the shared declarations into that unit and record the actual order. Do not merge a broken intermediate commit or duplicate a registry.

### First assignments ready for use

The following are examples for task descriptions after implementation is authorized. Replace each source reference with the actual checked revision. Use existing owners and their current branches. Do not create thirteen branches simply because there are thirteen documents.

**First assignment for Core on state.** Take Q1.1 and the donor portion of Q1.2. Own `crypto/quhash/**` and the agreed additions to `crypto/hashes/src/hashers.rs`. Coordinate manifest and lock edits with Integration. Read the four source deltas and import the seven named crate files from the final tree with notices. Verify the compiler floor, baseline hashes and independent known answers. Return the recorded results for default and serial builds, the earliest differing byte on failure, and a list of dependencies changed. Stop before DB, header or peer wiring. If the local record choice is open, keep the draft worksheet isolated. Report the donor case independently.

**First assignment for Core on payments.** Prepare the candidate contract table in [C1–C3](C1-C3-signing.md). Compare the current encoder, key reconstruction, flags and witness prefixes against the 44 corpus. Rebuild the framing trace using the illustrative bytes. Supply the suite and input-selector offsets (59 and 62 in the worked trace), the exclusive payload end (257), and one refusal each for changed chain, suite and malformed key length. Do not allocate the 87 byte. When framing is approved, implement C1 declarations with I before swapping any production call site.

**First assignment for Integration.** Collect I0 inputs. Reproduce the two historical genesis examples and address corpus. Ask C for approved payment and state encodings and N for the measured startup inputs. Mark each unresolved row and identify which tests can still proceed. Confirm the recovery history budget in [Q6](Q6-qualification.md) and which existing automation can retain the required source and evidence. Do not create a live identity from a deadline.

### What to do when a prerequisite fails

| Symptom | First check | Safe next action |
|---|---|---|
| An old test passes but the new case is absent | Inspect the actual executable test list, feature set, profile and fixture hash | Add the missing case to the correct target. Re-run old and new cases separately |
| Donor code expects a foreign field or newer standard-library method | Read the source delta and dependency declaration. Compare the reviewed byte effect and failure behavior | Implement a local adapter and test equivalence. Escalate a real contract or compiler-floor change |
| The commitment agrees at import and diverges on the next block | Compare point, complete logical cursor including skipped prefix, retained frames, spend set and next accepted event order | Replay the first differing update via Q1/Q3, compare before and after Q4 reopen. Keep the failed store intact |
| RPC reports the right chain while an old wallet accepts the wrong profile | Compare the expected local tuple with verification on the exact live connection and key inventory | Stop issuance/signing, fix the earliest missing check in I or W, repeat reconnect and refused-write tests |
| A wallet transfer fails only as input count grows | Compare actual serialized size, all three mass dimensions, effective fee and individual prevouts before assuming a signing error | Reproduce adjacent shapes in C4. Return the supported envelope to W/N. No automatic consensus or fee change |
| A receipt exists but the source tree, operator environment or parent run changed | Inspect provenance, run status and exact binary digests | Keep the historical receipt, record the affected evidence as open and follow E5 |

## Boundaries between editors

| Shared seam | Single writer and exact contract | Other contributors |
|---|---|---|
| `consensus/core/src/config/{params,genesis}.rs`, `network.rs`, `kaspad/src/{args,daemon,profile}.rs` | I owns profile row, inverse mapping, marker, startup and final wiring | C1 provides payment methods, Q2 supplies state/storage requirements, Q5 supplies peer restrictions. One coordinated patch |
| `crypto/addresses/src` | C1 owns proposed metadata-only `PaymentSuite`. I owns prefix allocation and address inverses | W/N/S consume approved vectors. Agree one writer for `lib.rs` exports |
| `consensus/core/src/pq_payment.rs`, validator, script engine and mining config | C1 propagates a validated `PqPaymentContext`. C2 owns key use, C3 owns message and VM, C4 owns policy | C4 consumes `Config.pq_payment_suite` and derived `pq_only()`. W consumes selected witness sizing. No public raw chain/suite constructor |
| Workspace manifests and lock | Integration resolves dependencies in one local workspace | Q1 supplies primitive dependencies, Q2 store dependencies, C1 metadata edge. No donor lock or broad unrelated upgrade |
| Stores, cache invalidation, factory | Q2 owns codec, family and batch helpers, safe open and retained state detection | Q3 uses helpers for ordinary updates. Q4 specifies checkpoint binding and cleanup. I checks identity before entry |
| `virtual_processor/processor.rs` and related state | Q3 owns acceptance and templates, then Q4 owns import verification and handoff | Agree shared types before editing. Never publish cached or indexed state before required durable operations succeed |
| Consensus API, manager and index reset | Q4 owns result propagation, stability and generation handling | Q5 updates both transport callers and error handling in the same compatible change. Verify inner and outer results |
| `testing/integration/src` | I owns identity tests, C6 payment boundaries, Q6 daemon and long scenarios | Integration owns shared helpers and workflow names. Do not rename a pilot check into a candidate result |
| `wallet/e2e` and H-series | W owns H2/H4, N owns H3, S owns H5 consumers | An offline receipt proves consistency only. Actual recovery and same-source checks are separate |
| Release inputs and CI | E coordinates producer revision, changes to shared workflows, build and operator evidence | S owns bundle internals. N owns public discovery and miner configuration. Preserve historical packaging |

These names are concrete engineering proposals where code does not exist yet. Record any approved interface change once, update the dependent cards and retest callers. Keep the order of validation, error behavior and trust boundaries even if symbols change.

## Common fixture contract

The following is a **checklist for test artifacts**. Use existing corpus schemas where applicable. Do not introduce these labels into consensus, user wallets, RPC or P2P. Create one independent expected record and one separately captured observation per case. Store canonical bytes as even-length lowercase hex, integer quantities losslessly, explicit units, field order and endianness. Keep missing, empty and zero distinct. Preserve historic fixtures under their original names.

| Evidence group | Minimum recorded fields and how to compare |
|---|---|
| Provenance | Target SHA/tree, donor SHA and path when used, toolchain, features, lock and artifact SHA-256, exact test names, manifest digest and source of expected bytes |
| Profile | Name, network ID, prefix/HRP, argv, Chain ID, genesis preimage/hash, admission, suite, signing context, header, state and DB versions. Compare locally expected values before receiving observations |
| Payment | Transaction version, ordered inputs with prevout script/amount/DAA/coinbase data, ordered outputs, fee, payload, per-input preimage/digest where applicable, public key, signature, witness, signed bytes, ID, full hash, actual mass dimensions and relay result |
| State | Source tip and point, parent order, accepted events, record bytes, cursor before/after, frame data, root and next root, UTXO totals, retained point, generation and stable flags. Compare local sequence numbers only within one store |
| Recovery | Original directory identity, last verified frame and bucket, durable checkpoint, interruption point, exact retry behavior, index view, watched outpoints, reboot without peer, subsequent accepted transaction |
| Consumer | Payout and coverage projection, reward, maturity, accepted payment and change, backup version and restore outcome, node/SQL/API/Socket/browser checkpoint hashes. Exclude private material |
| Negative | ID of positive parent case, exactly one changed fact where possible, expected rejection stage, observed error, forbidden side effects and a working retry |
| Runtime | Time base, actual host allocations, process/peer placement, sample counts, limits, failures, measured duration, queue/drain, raw observations and receipt hashes. Separate measured results from projections |

Example minimal case sequence for a reviewer following one transfer end to end.

1. Reproduce the historical 44 baseline. Generate an unfunded 87 destination for the reviewed candidate with the independent expected commitment. Ensure the old profile refuses it even with a valid checksum.
2. Bind a covered H2 payout, mine one real H3 reward and record the actual creating outpoint. Try just before eligibility and prove no accepted spend. Use the exact mature point with a valid fee, one recipient, one change and binary signed payload.
3. Compare the preflight, signed bytes and both node views by exact transaction ID and full hash. Verify the ordinary witness is 7,226 bytes per input **only if the reviewed framing is retained**. Changing a payload byte without re-signing must fail. Do not compare two newly generated randomized signatures for equality.
4. Let the relevant state cross the pruning boundary. Keep one unspent covered output for the recovered receiver. Reopen offline, compare queue continuation, restore the wallet and spend that outpoint. Compare archive bytes and H5 projection. A second test of an already spent outpoint must leave the committed view unchanged.
5. Re-run a selected-history change with a competing spend. Check accepted, removed and uncertain states, rescan the same confirmed history and compare the next template. If the original operation is no longer known accepted, preserve its original bytes and reservation per W. Never generate a replacement as an implicit recovery step.

## Handoff and review

Use the following as a task description or final work record. Replace every line with actual values. Leave a missing result marked unverified. Use sanitized paths and hashes for private evidence. Do not place secrets, private backups or unreviewed dumps in the repository or CI attachments.

```text
Assignment / responsible editor / files owned
Target base and tree / dependency heads and trees / donor SHA and paths
Approved inputs / unresolved rows / reviewed differences from source
Expected baseline / regression case and first failing observation
Edits by file and symbol / callers audited / compatibility behavior
Test executable and SHA-256 / toolchain / flags / exact command / selected cases
Passed / failed / ignored / unavailable with reason / elapsed time
Positive result / one-field rejection / forbidden side effect checked
Pilot fixture hashes before and after / restart or retry / actual scope
Artifact names, digests and access scope / unresolved limitations
Changed production + and - / tests + and - / generated and docs separate
Next owner / evidence they may use / actions still blocked
```

- A build is not a test, an ignored test is not a pass and a zero-match filter proves nothing. Confirm exact case names with `--list` before `--exact`. Use a matching `--ignored` when required. Preserve compiler and command failures. Record any unsupported target and run the supported target before claiming qualification.
- For a mismatch, pin the input and checkpoint, stop publication and compare the first differing stage. Identity → I, signed bytes → C1–C3, admission → C4–C6, record → Q1, persisted data → Q2, order → Q3, proof/export/install → Q4, peer flow → Q5, execution/time → Q6, payout → N, custody → W, projection → S, release → E. Re-run the smallest reproducer and each affected integrated case.
- If the proposed work needs a new protocol value, altered approval boundary, bypass, legacy rewrite, reset, different public algorithm or change to ownership rights, record the exact unresolved decision and stop that dependency. Continue independent checks. Unknown behavior must not be accepted by default.
- Review the combined tree with `git diff --check BASE HEAD` and `git diff --numstat BASE HEAD` using actual commit IDs. Assign mixed files by hunk, count retained copied code once, separate generated data and record actual additions/deletions. Re-estimate remaining work after the first durable DB reopen, resumed two-node sync and real 87 reward spend. Replace estimated rows only for work already measured.

**Budget reconciliation.** Q1–Q6 total 11,950 changed lines, C1–C6 total 3,230, I totals 1,180, W/N/S together total 3,100 and the integrated harness totals 1,210. These add to **20,670**, including 9,165 implementation/configuration and 11,505 verification lines. The [scenario range](../TESTNET_87_QUHASH.md#5-changed-line-budget) is 12,905–31,945. The additional instructions, handoff checks and experiment repetitions describe the same scope. They are not additive source estimates. Report any newly discovered engineering work outside those assumptions before treating this as a revised forecast.
