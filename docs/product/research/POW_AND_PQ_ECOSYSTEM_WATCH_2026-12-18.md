# PoW and post-quantum ecosystem watch — baseline (18 Dec 2026)

**2026-12-18 — owner-requested research baseline, not a decision.** Records how Kaspa and other proof-of-work (and selected reference) networks are preparing for quantum risk, so that Qaspa decisions can be re-checked against moving external evidence. It adds no D-item, package, CI gate or consensus change. Companion to the [PQ suites, state commitment and scale decision review](PQ_SUITES_STATE_SCALE_DECISION_REVIEW_2026-12-18.md).

**Freshness rule:** every row below carries the date it was checked. Treat a row older than 30 days as stale before using it in a decision. Re-check the primary source, not a news summary.

**Evidence labels:** **[P]** primary source (code, specification, author paper or official documentation) read in this pass; **[S]** secondary source (news, aggregators, AI summaries) — never sufficient alone; **[NF]** searched and not found. Several pages returned 403 or were only available as search summaries; those facts are marked [S] even when they describe primary material.

**Communication boundary:** this is a reading list. Do not comment, open issues or otherwise contact any monitored project, and do not cross-link Qaspa issues/PRs to them (see repository `AGENTS.md`). Upstream Kaspa references below are plain text on purpose.

## 1. Kaspa (inherited upstream) — checked 18 Dec 2026

| Item | Fact | Label |
|---|---|---|
| Target | "PQAI" hard fork targeted for late January 2027; plan described as not final. Existing Schnorr/ECDSA addresses expected to remain functional; long-term status of legacy signatures unresolved; migration voluntary. | [S] [OneKey, 13 Dec](https://onekey.so/blog/ecosystem/kaspa-targets-late-january-2027-for-pqai-hard-fork-to-advance-quantum-and-ai-resilient-security-7a7e8e32baa5/), [Kaspa News, 13 Dec](https://kaspa.news/articles/kaspa-plans-a-january-hard-fork-to-move-to-hash-based-cryptography-what-changes-what-it-costs-and-what-it-means-for-holders) |
| Code branch | rusty-kaspa branch `pq` is three commits ahead of master: Testnet 14 parameters (10 Dec, PQ activation always on), PQ fork activation parameters (13 Dec, `never` on mainnet/testnet-10/simnet/devnet), and rusty-kaspa PR 1199 merged 17 Dec. | [P] read via `gh api`, read-only |
| SLH-DSA | rusty-kaspa PR 1199: script opcode `OpSphincs` verifying FIPS 205 SLH-DSA; final commit selects one of the 12 FIPS 205 parameter sets by a script integer; charges 200,000 script units; signs a 32-byte message (current-transaction sighash via new `OpSigHash`). | [P] |
| WOTS+C | rusty-kaspa PR 1201 (open, 17 Dec): `OpWotsC`, w=32, 52 chains, 1,728-byte signature, 112,000 script units, one-time key. Author benchmark: per block 182 Schnorr 2-in/1-out vs 65 WOTS+C 2-in/1-out or 123 WOTS+C 1-in/2-out; blocks limited by transient mass (985,400 of 1,000,000). | [P] |
| ML-DSA | Skipped. The only stated reason found is a news paraphrase that its algebraic structure could help cryptanalysts. The author roadmap article (Medium) returned 403 and has no mirror. | [S] |
| QuHash | [arXiv 2612.16808v1](https://arxiv.org/abs/2612.16808) (10 Dec): hash-linked queue commitment; "Two edit histories reaching the same set may yield different digests"; consensus must fix update order; O(n) extra storage; no short membership proofs. **No QuHash code in rusty-kaspa** (`pq` branch still contains MuHash only), no KIP, no independent review found eight days after publication. | [P] paper, [P] repository tree, [NF] reviews |
| KIPs | No KIP for WOTS+C, SLH-DSA, SHRINCS, KAA, signature lifting or QuHash found in kaspanet/kips. Only third-party quantum drafts (P2MR draft from March 2026; P2PKH-via-P2SH draft by Ori Newman, 19 Oct 2026, empty body) and a community LtHash proposal (23 Oct 2026). | [P] |
| Throughput claim | 800–1,800 TPS with WOTS+C is a roadmap expectation quoted by news, not a measurement. | [S] |

**What Kaspa does well:** open branch with an activation flag and a separate testnet; standardized SLH-DSA plus a small one-time scheme; candid paper about QuHash trade-offs; old scripts keep working.
**Where Qaspa should not follow blindly:** legacy classical coins remain spendable indefinitely (large quantum-exposed pool); one-time WOTS+C keys move safety into wallet state (reuse = forgery); signatures over a 32-byte sighash; QuHash is unimplemented and history-dependent; schedule (late January) is tight relative to the 17 Dec code state.

## 2. Other proof-of-work networks — checked 18 Dec 2026

| Network | Status | Algorithm(s) | User choice | Old coins | Adopt / avoid for Qaspa | Label |
|---|---|---|---|---|---|---|
| Bitcoin | Proposals only | [BIP-360](https://raw.githubusercontent.com/bitcoin/bips/master/bip-0360.mediawiki) P2MR (Draft v0.13.0, 4 Dec): removes key path, "does not, by itself, protect against short exposure quantum attacks"; specifies no PQ algorithm. [Delving design, 7 Dec](https://delvingbitcoin.org/t/design-for-a-bitcoin-cryptography-upgrade/3338): SHRINCS (stateful-capable hash-based, up to 5,777-byte signatures, 548 bytes for stateful signers) plus optional P-521 leaf | Possibly (optional leaves) | Group explicitly takes no stance on freezing/burning | Adopt: conservative hash-based direction, Merkle of spend paths. Avoid: signer state in money custody | [P] |
| Zcash | Partly mainnet | [Ironwood quantum recoverability](https://zcash.github.io/ironwood/concepts/quantum-recoverability.html): "not a post-quantum shielded protocol by itself"; PQ opcodes / PQ pool planned 2027 | No | Move value into the new pool | Adopt: design an emergency recovery path in advance. Avoid: calling recoverability "PQ" | [P] concept page, [S] dates |
| Monero | Plan | [research-lab #167](https://github.com/monero-project/research-lab/issues/167) (5 Dec): FCMP++/Carrot classical first, then Jamtis PQ privacy, then full PQ with a turnstile; SPHINCS+ proposed for spend authorization; primitives disputed | No | Turnstile (undefined) | Watch: primitive selection debate | [P] |
| Dogecoin | Experiment | Phase 1 "live on mainnet": Falcon-512 / Dilithium2 / Raccoon commitments not verified by nodes; consensus opcode only discussed | Yes (three schemes) | Non-enforced | Avoid: commitments without verification are not security | [S] |
| Bitcoin Cash | Developer preview | [Quantumroot vaults](https://bitcoincashresearch.org/t/quantumroot-quantum-secure-vaults-for-bitcoin-cash/1663): SHA-256 only, LM-OTS 2,180-byte signature, ~1.3 KB per UTXO; author warns against holding funds without an audited wallet | Possibly | Vault without sweep | Adopt: vault concept. Avoid: unaudited custody | [P] post, [S] activation |
| Nervos CKB | Mainnet | [SPHINCS+ lock](https://docs.nervos.org/docs/ckb-features/native-quantum-resistance), 12 user-selectable parameter sets, signatures 7,856–49,856 bytes; ScaleBit audit; community wallet; one signature covers all inputs sharing a lock | Yes | User moves cells | Adopt: closed parameter list, per-lock signature sharing idea. Avoid: very large default signatures | [P] (page has an internal status inconsistency) |
| Abelian | Mainnet (since 2022, per secondary) | Lattice scheme "inspired by" Dilithium, not FIPS 204 | Not found | None (PQ from launch) | Avoid: non-standard lattice constructions without public audit | [S] |
| Mochimo | Mainnet | WOTS+ since 2018, address changes on every spend | No | — | Avoid: one-time key state as default custody | [S] |
| QRL | 1.x PoW live (XMSS); 2.0 is PoS, testnet | ML-DSA-87 for 2.0; SLH-DSA after mainnet | Not found | v1→v2 migration not ready | Adopt: standardized ML-DSA at a high level | [P] [roadmap](https://www.theqrl.org/roadmap.md) |
| Litecoin | Nothing | — | — | — | Avoid: premature resistance claims (MWEB claim later called wrong) | [S] |
| Alephium, Ergo | Nothing found | Ergo Sigma protocols on secp256k1 | — | — | Watch | [NF] |
| Kadena | Organization wound down Oct 2025 | — | — | — | Drop from watch list | [S] |

## 3. Non-PoW reference networks (decision-relevant only) — checked 18 Dec 2026

| Network | Fact | Label |
|---|---|---|
| Sui | ML-DSA-65 native signatures; key is a 32-byte seed from the same recovery phrase; SLH-DSA vault in Move targeted H1 2027. Mainnet date conflicts between sources (protocol 145 on 9 Dec vs Q1 2027 in the official blog of 3 Dec). | [P] [blog](https://www.sui.io/blog/making-sui-quantum-ready), [S] news |
| Aptos | AIP-137 SLH-DSA-SHA2-128s (7,856-byte signature, 32-byte key), opt-in via key rotation; AIP notes hardware wallets "may have trouble", ~75 s per signature estimated on a Trezor Model T. | [P] AIP text, [S] status |
| Algorand | Falcon-1024 accounts (~1,280-byte signature, ~1,793-byte key); rekey supported. | [P] [technical brief](https://algorand.co/blog/technical-brief-quantum-resistant-transactions-on-algorand-with-falcon-signatures) |
| Ethereum | Hash-based signatures for consensus (devnets); EIP-8141 account path is Draft with a 100,000 verification-gas cap. EIP-7864 binary state tree cites hash-only PQ safety as one motivation. | [P] [EIP-8141](https://eips.ethereum.org/EIPS/eip-8141), [EIP-7864](https://eips.ethereum.org/EIPS/eip-7864) |
| Solana | Accounts lattice hash (SIMD-0215) activated; [ePrint 2026/2083](https://eprint.iacr.org/2026/2083) reports polynomial-time collision attacks on LtHash16 parameters (page 403; summary only). | [P] SIMD, [S] attack details |

## 4. Standards and cryptanalysis signals — checked 18 Dec 2026

- [CIRG statement, 30 Nov](https://cirg.org/statements/1): quantum quasi-polynomial algorithm against certain module-lattice problems; "galactic" cost at standard parameters; recommends continuing the transition, the highest affordable security level, hybrids with different mathematics, crypto-agility and additional standards. [IBM, 1 Dec](https://research.ibm.com/blog/anthropic-pqc-security): cost grows exponentially with module rank. NIST reaction: [NF]. [P]
- NIST IR 8547 final (Oct 2026): classical signatures deprecated after 2030, disallowed after 2035; hybrids accommodated but "typically expected to be temporary measures"; dual signatures require all components to verify. FIPS 206 (FN-DSA) still not final; SP 800-230 (limited-use SLH-DSA) still draft; additional-signature round 3 expected to run about two years from May 2026. [P]
- RFC 9955 (hybrid signature spectrums, informational) and RFC 10073 (composite ML-DSA with classical partners, Proposed Standard, Nov 2026). No standard PQ+PQ composite. [P]
- Implementation: RustCrypto `ml-dsa` had three advisories in 2026 (duplicate hint indices accepted, Decompose timing, UseHint); `libcrux-ml-dsa` RUSTSEC-2026-0125; multiple 2026 side-channel/fault papers on ML-DSA and SLH-DSA. No independent audit of the RustCrypto crates found. [S]

## 5. Monitoring plan (proposal, not a gate)

**Cadence:** weekly during the Kaspa fork window (until one month after its activation or cancellation), then monthly. Each pass updates the "checked" date of the rows it touched and appends dated changes to a short changelog at the end of this file; superseded facts stay visible with their dates.

**Sources:** rusty-kaspa branch `pq` commit list and open PRs touching `crypto/`, `consensus/core/src/muhash*` or opcodes; kaspanet/kips PR list; kaspanet/research tree (`quhash/`); arXiv listing for 2612.16808 versions; [bitcoin/bips](https://github.com/bitcoin/bips) and [Delving Bitcoin](https://delvingbitcoin.org/); [Zcash ZIPs](https://github.com/zcash/zips) and Ironwood docs; Monero research-lab; [Nervos talk](https://talk.nervos.org/); [QRL weekly](https://www.theqrl.org/weekly/); [NIST PQC project](https://csrc.nist.gov/projects/post-quantum-cryptography) and pqc-forum; [CIRG statements](https://cirg.org/); RustSec advisories for `ml-dsa`, `slh-dsa`, `libcrux-ml-dsa`, `blake2`.

**Re-evaluation triggers for Qaspa (report to owner, do not act automatically):**
1. Any improvement of the module-lattice attack that is claimed to touch standardized ML-DSA ranks.
2. A new advisory in the signature or hash crates Qaspa pins.
3. Kaspa merges a QuHash implementation, publishes its migration, or postpones/cancels the fork.
4. Independent analysis of QuHash or of canonical hash trees at large UTXO scale.
5. FIPS 206 final, SP 800-230 final, or NIST guidance on PQ+PQ hybrids.
6. Hardware-wallet vendors shipping production ML-DSA or SLH-DSA signing.

## Changelog

- 2026-12-18 — baseline created.
