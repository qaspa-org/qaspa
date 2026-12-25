# Millennium security: 50-question critical review and native PQ measurements

**2026-12-14 — research, not a protocol activation.** Supplements [D19/R21 Millennium assurance](MILLENNIUM_QUHASH_ASSURANCE_2026-12-14.md). Owner priority: reliability and preservation of monetary ownership over peak TPS. Existing Testnet direction and #90 qualification remain unchanged. The 50 questions below are one structured research review, not 50 independent auditors or 50 completed formal proofs.

## 1. Decision-facing summary

1. **Mainnet signature shortlist:** SLH-DSA-SHA2-256s (category 5) is the conservative stateless hash-based candidate; SHAKE-256s is a distinct hash-instantiation comparator. SLH-DSA-SHA2-192s (category 3) is a strong cost/assurance comparator. ML-DSA-87 is the performance comparator and possible independent-family component of an AND hybrid. Do not select an unstandardized reduced-signature parameter set to gain TPS.
2. **Diversification:** independently keyed ML-DSA-87 AND SLH-DSA-SHA2-256s is a serious research candidate for the strongest ownership hedge. It requires both valid signatures on one unambiguous chain-bound transcript. It is not a selected or implemented consensus suite. Shared hash, transcript, RNG, implementation, key loss and authorization mistakes can defeat the hedge. A single SLH-DSA suite may offer better overall operational reliability than an unnecessarily complicated default hybrid.
3. **State:** retain T32 qualification in #90. For monetary Genesis compare canonical full-width 384-bit (T48) and 512-bit (T64) commitments against framed QuHash with equal security targets. Existing 32-byte transaction IDs, header IDs, address/key commitments, PoW and wire semantics must be audited separately. No silent widening or fallback. T48 is a good first research baseline; T64 is a long-horizon comparator, not an automatic selection.
4. **Differentiation:** the inspected Kaspa #1199 prototype uses SLH-DSA-SHA2-128s (category 1) on a 32-byte sighash; the proposed QuHash schema uses 48-byte internals and a 32-byte root. Choosing, implementing and qualifying a higher standardized signature category and a wider external authenticated-state commitment could establish specific, measurable advantages. We cannot claim that Qaspa as a whole is safer, or that an algorithm will never age, until the integrated evidence and independently challengeable assumptions justify those claims.

## 2. Primary sources and why they matter

- [FIPS 204 ML-DSA](https://csrc.nist.gov/pubs/fips/204/final), [FIPS 205 SLH-DSA](https://csrc.nist.gov/pubs/fips/205/final), [NIST IR 8547 final, Oct 2026](https://csrc.nist.gov/pubs/ir/8547/final), [NIST ACVP prerequisites](https://csrc.nist.gov/Projects/cryptographic-algorithm-validation-program/prerequisites): standards, categories, correct hash prerequisites and prehash strength. A primitive category is not a chain-wide security rating.
- [NIST SP 800-230 initial draft, Apr 2026](https://csrc.nist.gov/pubs/sp/800/230/ipd): reduced signatures have a strict 2^24 signatures/key bound and are not approved for general-purpose use in the draft. [RFC 9909](https://www.rfc-editor.org/rfc/rfc9909.html) records the standard SLH-DSA lifetime limit of 2^64 signings per key. Count all signing operations, not accepted transactions alone.
- [NIST SP 800-208](https://csrc.nist.gov/pubs/sp/800/208/final) and [UK NCSC](https://www.ncsc.gov.uk/whitepaper/next-steps-preparing-for-post-quantum-cryptography): stateful LMS/XMSS demand reliable lifetime state; SLH-DSA avoids this one-time-key bookkeeping but costs more signing time and bytes.
- [Hülsing/Kudinov 2022, corrected tight SPHINCS+ proof](https://opencryptology.org/2022/346), [2024 machine-checked tight proof](https://opencryptology.org/2024/910): stronger evidence than a claim that hash-based signatures are simply secure. Earlier proof flaws were identified and corrected. The 2024 artifact uses EasyCrypt, not Lean. No independent kernel build was performed here.
- [NIST authors' 2022 attack on old SHA-256 category-5 SPHINCS+ parameters](https://csrc.nist.gov/pubs/conference/2022/09/28/breaking-category-five-sphincs-with-sha256/final): ~40-bit classical concrete-strength loss, not practical forgery of final FIPS 205. [Current IETF COSE draft](https://datatracker.ietf.org/doc/html/draft-ietf-cose-sphincs-plus): final FIPS 205 uses SHA-512 for affected SHA2 category 3/5 functions; also cites newer stateful hash-scheme attacks. Verify exact standardized instantiation, not family name alone.
- [Strenzke Oct 2026 HSS/LMS/XMSS SHA-2 preprint](https://opencryptology.org/2026/2635): multi-target effects can cross keys and affect narrow chaining-state assumptions. Not an attack on SLH-DSA-SHAKE or proof of a practical attack. Highlights why even hash-only designs need continuing cryptanalysis and concrete security accounting.
- [CIRG Nov 30 2026](https://cirg.org/statements/1/): reported lattice algorithm does not practically break NIST parameter sets; favors highest affordable strength, independent-family hybrids and agility. [IETF RFC 9955](https://www.rfc-editor.org/rfc/rfc9955.html), [Bindel et al. 2017](https://eprint.iacr.org/2017/460): conditions and downgrade/non-separability pitfalls of hybrid signatures.
- [NIST IR 8610 May 2026](https://csrc.nist.gov/pubs/ir/8610/final): additional signature candidates FAEST, HAWK, MAYO, MQOM, QR-UOV, SDitH, SNOVA, SQIsign, UOV reached round 3; candidates are not finalized replacements. [NIST crypto agility CSWP 39 update](https://csrc.nist.gov/pubs/cswp/39/upd1/considerations-for-achieving-crypto-agility/final): evolve while maintaining ongoing security; no automatic downgrade.
- [NIST hash functions](https://csrc.nist.gov/Projects/Hash-Functions), [Grover](https://arxiv.org/abs/quant-ph/9605043), [Brassard/Hoyer/Tapp](https://arxiv.org/abs/quant-ph/9705007), [Amy et al. quantum SHA-2/SHA-3 costs](https://arxiv.org/abs/1603.09383): distinguish classical collisions, fixed-target quantum searches, generic quantum collision queries and concrete fault-tolerant circuit resources. Wider output is a conservative margin, not proof against all future attacks.
- [Blockchain PQ signature benchmarking preprint](https://arxiv.org/abs/2510.09271), [2026 comparative ledger signature benchmark](https://www.mdpi.com/2413-4155/8/11/340): actual costs vary with hardware, libraries, scheme and workload. Neither external experiment is Qaspa node throughput.
- [QuHash paper](https://arxiv.org/html/2612.16808v1), [Lean source at 152a254f](https://github.com/kaspanet/research/tree/152a254f434bcfcdd1e0baa112ffd5ba3ad1a89b/quhash/lean), [benchmark + proposed storage/rollback design](https://github.com/michaelsutton/quhash-bench/tree/0b6d498c17a5fb208f532ad76e31b7c28dce9e6dc1c5808bff303193abf883d8), [raw full 21-row matrix](https://github.com/michaelsutton/quhash-bench/blob/0b6d498c17a5fb208f532ad76e31b7c28dce9e6dc1c5808bff303193abf883d8/results/linux-throughput-patterns-50m-pass1/throughput-matrix.csv). The formalized model and practical framed format are different.
- [Kaspa roadmap, Dec 13](https://someone235.medium.com/kaspas-roadmap-to-the-pqai-era-f8a2560c194e); [open SLH-DSA PR #1199](https://github.com/kaspanet/rusty-kaspa/pull/1199) inspected at head 634ba32c9000b81048049e613bd30fdaa01a4158. Qaspa [#90](https://github.com/qaspa-org/qaspa/pull/90) inspected at head 1ad93e5526c3b76a7a74239262e9f6a337210852, [actual T32 source](https://github.com/qaspa-org/qaspa/blob/1ad93e5526c3b76a7a74239262e9f6a337210852/consensus/core/src/utxo/state_commitment.rs). Upstream schedule is not a security proof or a finalized Mainnet choice.

## 3. Actual native OpenSSL signature experiment

[Executed C source](fixtures/pq_signature_native.c), [raw CSV](fixtures/pq_signature_native_results.csv). Source Git blob 13ce3796753fb0c4f50a8d1c5bf5893aa1065379, SHA-256 22d813f7040e52b29cabc6dd2f3cf14e95d023080756a0b0995eb21c4e5aee33. Final CSV Git blob 34eb348e0c0fc15b5f40bd8d41df4b4fd347bcf2, SHA-256 b21f0ca3ac580e09ba866930a9af034effc6119e06502049cd50b73021685083. These are exact local executed file bytes.

Linux x86-64 virtualized Intel Xeon Platinum 8573C, OpenSSL default provider 3.5.5 (runtime), GCC 14.2.0, -O2, one logical CPU via taskset -c 0, shared-host noise, 512-byte synthetic messages, fixed nonempty test context, disposable keys and ordinary provider randomization. Same provider for signing/verification; no independent implementation or full ACVP suite. 3 sign operations, 90 timed verifications, plus 3 immediate positive verifies and 5 rejection checks per variant. Fresh API context each operation; verification reuses three messages/signatures and same key. Sign sample is deliberately small and not a tail-latency estimate. Initial combined invocation timed out after eight completed rows; the remaining five algorithms were completed in isolated invocations. No unfinished measurement is labeled PASS. Total **13/13 selected configurations, 39 real signatures, 1,170 timed positive verifications, 39 immediate positive verifications, 65 negative checks**. Negative cases: modified message, modified signature, truncated signature, wrong context, wrong key. Any verification error/nonacceptance counts as a rejection; error classes are not individually qualified. Timing includes native API initialization, not transaction decoding, disk, network or wallet persistence. No simulated quantum attack.

| Algorithm | Key + signature B | Sign median ms | Verify median ms | Category |
|---|---:|---:|---:|---:|
| ML-DSA-44 | 3732 | 0.827 | 0.112 | 2 |
| ML-DSA-65 | 5261 | 2.472 | 0.242 | 3 |
| ML-DSA-87 | 7219 | 2.338 | 0.341 | 5 |
| SLH-DSA-SHA2-128s | 7888 | 560.731 | 0.367 | 1 |
| SLH-DSA-SHAKE-128s | 7888 | 1476.894 | 1.608 | 1 |
| SLH-DSA-SHA2-192s | 16272 | 1023.376 | 0.726 | 3 |
| SLH-DSA-SHAKE-192s | 16272 | 3350.354 | 2.628 | 3 |
| SLH-DSA-SHA2-256s | 29856 | 1431.539 | 1.437 | 5 |
| SLH-DSA-SHAKE-256s | 29856 | 3700.528 | 4.225 | 5 |
| SLH-DSA-SHA2-192f | 35712 | 79.555 | 3.308 | 3 |
| SLH-DSA-SHAKE-192f | 35712 | 213.320 | 8.393 | 3 |
| SLH-DSA-SHA2-256f | 49920 | 166.398 | 3.522 | 5 |
| SLH-DSA-SHAKE-256f | 49920 | 371.209 | 9.874 | 5 |

The s variants reduce bytes and verification work here; f means faster signing, not necessarily faster node verification. SHA2-256s takes ~1.4 seconds to sign but ~1.4 milliseconds to verify on this particular host. This is evidence for feasibility investigation, not network performance. In particular SHAKE-256s had a 65.162 ms max observed verify (shared host); do not convert medians into guaranteed validator capacity. SHA2-192s has about twice the bytes of the Kaspa 128s prototype; SHA2-256s ~3.78x. Compared with current Qaspa 44, 256s ~8x authorization bytes. A simple sum for ML-DSA-87 AND 256s is 37,075 bytes and ~1.78 ms combined median-component verification (not a measured hybrid). At 10 one-input payments/s, raw 256s authorization is ~2.39 Mbit/s and ~9.42 TB per Julian year if retained uncompressed in a full archive; hybrid ~2.97 Mbit/s and ~11.70 TB. At 100/s multiply by ten. Actual transaction overhead, witness/transport policy, disk, multiple inputs and replication are additional. 10 BPS does not establish TPS.

## 4. Real cryptographic hash-width reference experiment

[Executed Python source](fixtures/pq_tree_width_reference.py), [raw JSON](fixtures/pq_tree_width_results.json). Source local Git blob 89fa4e06b516614b65bd92f27897fd017cc2460e; JSON local Git blob ffffa77371889600d9a4f3e0db6578e101d71981. Same virtual host, taskset -c 0, Python hashlib native crypto backends, 10,000 synthetic full records, independent sorted recursive Patricia reconstruction, three timed full rebuilds per profile. Confirmed four T32 Rust constant vectors (empty, singleton, pair, changed DAA), and for each of five profiles: permutation invariance, DAA mutation detected, missing record detected, duplicate rejected. Distinct BLAKE2b widths use explicit keyed public domain tags and full width; SHA3 comparators use length-prefixed domain labels. The wider formats are research candidates, not protocol definitions.

| Profile | Root B | Median ms | Result |
|---|---:|---:|---|
| BLAKE2b-256 | 32 | 103.082 | PASS model |
| BLAKE2b-384 | 48 | 103.079 | PASS model |
| BLAKE2b-512 | 64 | 129.255 | PASS model |
| SHA3-384 | 48 | 146.796 | PASS model |
| SHA3-512 | 64 | 154.397 | PASS model |

The 48-byte BLAKE2b result is effectively tied with 32-byte within noise on this limited in-memory workload; 64-byte median ~25% slower, SHA3 slower here. This is **not** the cost of widening a live Qaspa node: no RocksDB, retained roots, cache, pruning, concurrent updates or real IBD. Full-width 384/512 generic quantum collision-query exponents are ~128/~170.7, versus ~85.3 for 256 bits under idealized models. The fixed-target quantum preimage exponents are ~192/~256 versus ~128. Do not interpret these as practical attacks or signature security categories. At 10 blocks/s an additional 16/32 bytes per commitment contributes ~5.05/10.10 GB per Julian year of raw header fields, before all other overhead; transactions do not directly grow from that field. Widening all consensus identifiers has separate costs.

## 5. Fifty explicit critical-review questions

Legend: **S** = checked against the referenced standards/research/code; **E** = supported by the executed experiment or earlier reproducible model in the linked dossier; **O** = materially unresolved before final selection. A row may have multiple labels. These are scoped checks, not certifications.

| # | Review question | Finding / disposition |
|---:|---|---|
| 01 | Is current ECC ownership defensible long-term? | S: Shor motivates replacing classical authorization; Qaspa must not inherit a legacy monetary path. |
| 02 | Are encryption and digital signatures interchangeable? | S: no; ownership authorization is a signature problem, confidentiality/key establishment separate. |
| 03 | Is ML-DSA already practically broken? | S: CIRG does not establish that; retain Testnet choice. |
| 04 | Does 87 diversify the lattice assumption of 44? | S: no; higher category, same family. |
| 05 | Is hash-only proof unconditional? | S: no; it relies on concrete hash/PRF/tweakable assumptions. |
| 06 | Has a SPHINCS+ proof ever failed? | S: yes, older proof flaw corrected in 2022 and formally revisited 2024. |
| 07 | Is machine-checked proof available? | S: EasyCrypt artifact, but independent build and actual Rust refinement O. |
| 08 | Are old SHA256 category-5 SPHINCS+ parameters safe by name? | S: old instantiation lost ~40 classical bits; final standard differs. |
| 09 | Does 2026 stateful SHA2 attack break SLH-DSA? | S: no such transfer established; multi-target assumptions need review. |
| 10 | Is a large NIST category a millennial guarantee? | S: no; strength, custody, agility and concrete attacks separate. |
| 11 | Which standards already exist? | S: FIPS 204/205 and SP 800-208; no private scheme needed. |
| 12 | Can compact SP 800-230 signatures be the default? | S/O: draft limited to 2^24 signings/key, not approved general-purpose; reject default shortcut. |
| 13 | Is stateless signing literally unlimited? | S: standard bound 2^64 operations/key, not accepted payments. |
| 14 | Can stateful WOTS/LMS/XMSS tolerate stale restores automatically? | S/O: no; independent durable secret-use state would need proof and adversarial tests. |
| 15 | Can ordinary SLH-DSA avoid one-time-key tracking? | S: yes under standard security assumptions and lifetime bound. |
| 16 | Do f variants save validation cost? | E: not on this host; they sign faster but verify slower and grow bytes. |
| 17 | Is 192s feasible at primitive level? | E: SHA2 ~1.02s signing/~0.73ms verify; O whole-wallet/chain costs. |
| 18 | Is 256s feasible at primitive level? | E: SHA2 ~1.43s/~1.44ms; O low-end/mobile/consensus. |
| 19 | Is SHAKE universally faster/safer? | E/S: slower on this host; different instantiation, no universal superiority. |
| 20 | Is category-5 ML-DSA a competitive fallback candidate? | E/S: compact 7219 B; not runtime OR fallback and not independent hash-only protection. |
| 21 | Can two families hedge one family failure? | S/O: robust AND-combiner reasoning under independent keys, same transcript, non-downgradable verifier; exact protocol proof pending. |
| 22 | Does OR offer that hedge? | S: no, a weaker allowed path defeats it. |
| 23 | Does AND automatically resist common-mode failure? | S: no; hash/entropy/codec/custody compromise and lost key remain. |
| 24 | Is hybrid cost measured directly? | O: only component sizes and timings summed; native composed signer/verifier and failure cases not run. |
| 25 | Can signature be stripped or suite switched? | S/O: reject by committed suite/key authorization and transcript; exact negative tests needed. |
| 26 | Can higher-category scheme sign a narrow prehash safely at claimed level? | S/O: prehash must match intended strength; inspect all 32-byte transaction/key commitments and use exact pure/prehash mode. |
| 27 | Does signing full message include chain identity? | O: production canonical transcript must bind chain, suite, both keys if hybrid, all relevant transaction semantics. |
| 28 | Are wrong-message/signature/key/context and truncation rejected? | E: 65/65 local checks across 13 profiles. |
| 29 | Are sizes independently confirmed? | E: C checked all 13 provider raw public key and signature lengths. |
| 30 | Is real native signature execution available? | E: 39 signed messages, 1209 positive checks; same provider, not independent interoperability or ACVP. |
| 31 | Is the old MuHash proof quantum-safe? | S: discrete-log assumption fails under Shor, not a demonstrated fixed-header valid-snapshot forgery. |
| 32 | Does QuHash use only hash assumptions? | S: abstract reduction conditional on collision resistance and legal transitions. |
| 33 | Does Lean prove framed real node? | S/O: no, frame/skip/byte/DB refinement remains. |
| 34 | Can logical queue grow without bound at six inspections? | S/E: <=2n under model; tested legal histories; not retained fork DB bound. |
| 35 | Is QuHash order independent? | S/E: no; different histories can produce different root. |
| 36 | Does a canonical full-record tree recover from set alone? | S/E: yes at mathematical/model level; production persisted import still needs qualification. |
| 37 | Is full record/metadata bound? | E: actual four T32 source vectors and mutation tests matched. |
| 38 | Is wider root technically testable now? | E: five real-hash reference profiles and four T32 vectors; no production widths selected. |
| 39 | Does T48 necessarily cost much more CPU? | E/O: similar small Python rebuild median; cannot extrapolate to live storage/IBD. |
| 40 | Is T64 automatically better than T48? | S/O: larger generic margin; wider roots/consensus costs and actual node impact require measurement. |
| 41 | Is 48-internal/32-external fully 384-bit binding? | S: no; outer boundary remains 32 bytes, game-specific analysis needed. |
| 42 | Does a wider state root make entire ledger equally strong? | S: no; txid/header/PoW/address commitments and history authority separate. |
| 43 | Is tree universally faster/slower than queue? | S: upstream matrix changes winner with spend distribution; dense tree is not T32. |
| 44 | Is optimized RemovalIndex proven for repeat records? | S/E/O: generic reinsertion shortcut counterexample; specialized forward uniqueness needs actual DAG proof. |
| 45 | Does logical queue rollback look viable? | E/O: previous 13,184 model transitions pass; native frames, storage and crash safety open. |
| 46 | Is T32 full-depth real IBD qualified? | O: earlier exact job failed; current #90 must finish and retain actual same-head evidence. |
| 47 | Are all wider trees and hybrid ready to deploy? | O: no; only reference models and component signatures, no change to production consensus. |
| 48 | Do larger witnesses threaten decentralization? | E/O: raw bandwidth/storage calculations material; test real operator hardware, archive/prune, P2P, fee/mass and invalid-input resource costs. |
| 49 | Can we guarantee no forced migration ever? | S/O: cannot guarantee primitive life; design owner-respecting evolution, no expiry/confiscation, historical verification and tested archival restore. |
| 50 | Can Qaspa market stronger security now? | S/O: specify research targets now; after implementation and qualification, cite exact category/width and evidence relative to pinned upstream. Never imply guaranteed superiority of whole chains. |

## 6. Next evidence, bounded and non-duplicating

Keep #90 on existing path; no silent change to operational Testnet or actual consensus. Before selecting monetary Mainnet, prioritize (A) SHA2-192s/256s and ML-DSA-87 independent Rust/OpenSSL cross-vectors and canonical payment API, negative resource/encoding cases; (B) single and AND wallet restore/signing/verification with no optional weak authorization; (C) same-width T32/T48/T64 and framed QuHash native replay with long-retention/IBD/GC, adversarial workload and actual signed payments; (D) explicit whole-protocol hash-width inventory and security claims; (E) formal review and independent reproduced proof builds. Reuse existing code and tests. Research envelope ~1.5–4.0k additional handwritten LOC for signatures/composition tests and width inventory/fixtures before choosing production implementation, excluding existing D19 work; complexity 7/10, confidence 8/10 that the shortlist merits testing and 5/10 in a final winner. No extra production subsystem or permanent CI gate authorized. Source and experiment receipts are auditable; external security audit, formal kernel reproduction, real-node benchmarks and final Mainnet owner decision remain open.
