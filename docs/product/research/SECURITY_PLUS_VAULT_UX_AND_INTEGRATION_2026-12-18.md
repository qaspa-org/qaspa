# Security+ vault — user experience and integration scenarios (18 Dec 2026)

**2026-12-18 — owner-requested design research, not a product or protocol decision.** Describes how a two-level wallet ("Main" everyday balance and "Vault" for high-value holdings) should behave for users, exchanges, pools and hardware wallets if the owner selects a vault suite. The cryptographic option and its costs are analysed in the [decision review](PQ_SUITES_STATE_SCALE_DECISION_REVIEW_2026-12-18.md) (recommended there: Standard ML-DSA-65; Vault ML-DSA-65 AND SLH-DSA-SHA2-192s). Earlier sketch: [PQ money and application data boundary (14 Dec)](PQ_MONEY_AND_APPLICATION_DATA_BOUNDARY_2026-12-14.md). No UI, consensus or wallet format is approved here.

**Evidence labels:** facts from external precedents are linked; everything marked **Design proposal** is the reviewer's recommendation.

## 1. Precedents that shape the design

| Precedent | Fact | Lesson |
|---|---|---|
| Bitcoin bech32 rollout | In the 2019 Optech survey, 19 of 23 popular wallets/services could pay bech32 addresses — about two years after SegWit activation; "Wallets that only receive to bech32 addresses can't pay services that lack sending support"; one service reported +50% address-related support tickets ([Optech](https://bitcoinops.org/en/bech32-sending-support/)) | Integrator support lags by years unless the reference library supports every address type from day one |
| Taproot withdrawal incident (Dec 2021) | A user reported a bc1p withdrawal that the exchange handled as a different output type and lost; claims were not independently verified ([ForkLog](https://www.forklog.com/en/binance-blamed-for-bitcoin-loss-in-withdrawal-to-taproot-format-address/)) | Unknown address versions must be rejected loudly, never "converted" |
| Ledger / Sparrow account types | Script types are separate accounts with separate derivation paths under one seed ([Sparrow](https://sparrowwallet.com/docs/quick-start.html)) | Separate accounts under one recovery phrase work; technical labels confuse users |
| BIP-345 / Coinbase Vault / Casa | Delayed withdrawal with cancel-to-recovery path (BIP-345, not activated, [bips.dev](https://bips.dev/345/)); custodial 48-hour delay with instant cancel (Coinbase Vault FAQ, summary only); multi-key recovery with fixed waiting periods (Casa, summary only) | Real vault safety features (delay, cancel, separate keys) need either covenants or custody; a client-side delay is not consensus security |
| Aptos AIP-137 | SLH-DSA-128s opt-in; hardware wallets "may have trouble", ~75 s per signature estimated on a Trezor Model T | Expect very slow hardware signing; show progress |
| Nervos CKB | 12 user-selectable SPHINCS+ parameter sets; inputs with the same lock share one signature; minimum 73 CKB per quantum-lock cell ([docs](https://docs.nervos.org/docs/ckb-features/native-quantum-resistance)) | Too many parameter choices are a burden; shared signatures make consolidation affordable; minimum amounts must be explained |
| Kaspa KIP-9 | Storage mass makes tiny outputs expensive; wallets may refuse payments below ~0.2 KAS and use larger/more inputs to avoid fragmentation ([KIP-9](https://raw.githubusercontent.com/kaspanet/kips/master/kip-0009.md)) | Qaspa inherits this; the wallet must explain minimums instead of failing silently |
| Sui | ML-DSA key derived as a 32-byte seed from the same recovery phrase ([blog](https://www.sui.io/blog/making-sui-quantum-ready)) | One phrase can safely cover several schemes with domain separation |

## 2. Core model (design proposal)

- **One wallet, one recovery phrase, two accounts:** "Main" (Standard suite) and "Vault" (vault suite). Keys are derived from the 24-word root with domain separation per suite and role (`root → suite → role → index`). Restore searches both accounts (limits in scenario 14). Advanced users may create a vault under a *separate* phrase for true cold storage.
- **Balances are never mixed.** Home screen shows "Available" (Main) and "In vault" (Vault) separately, plus a total. Pending vault spends are shown as such.
- **Human labels, technical detail on demand.** "Main" / "Vault" in the UI; the exact suite ID (e.g. `ML-DSA-65`, `ML-DSA-65 + SLH-DSA-SHA2-192s`) visible in details and in the SDK/API.
- **Distinguishable addresses.** The vault suite has its own address version, so the encoded address differs visibly from Main addresses; the wallet shows a "Vault address" badge whenever one is displayed, scanned or pasted.
- **Defaults:** new users get Main only; the Vault is offered when the Main balance passes a user-visible threshold or on demand. Change from a vault spend returns to the Vault, never silently to Main.

## 3. Scenarios

| # | Scenario | Expected behaviour (design proposal) |
|---|---|---|
| 1 | Receive into Main | Fresh address per request by default (public key stays hidden until first spend). |
| 2 | Receive into Vault | Explicit "Receive to vault" with badge; warns if the expected amount is below the vault minimum (§4). |
| 3 | Move Main → Vault | One action "Add to vault". Shows: network fee now, estimated fee and signing time for a later vault spend, and recommends moving fewer, larger amounts. |
| 4 | Move Vault → Main | Separate protected flow: re-authentication, clear fee and time estimate, progress indicator during slow signing, confirmation of destination account. |
| 5 | Pay an external address from the Vault | Same as 4; destination type shown ("Main-type", "Vault-type", "exchange"). |
| 6 | Exchange withdrawal **to** a Vault address | Costs the exchange nothing extra (same 32-byte output). Requires the exchange's address validator to accept the vault version; if it does not, the exchange must reject the address — never convert it. |
| 7 | Deposit **from** the Vault to an exchange | Normal output to the exchange's address; only the user's vault signature is large. |
| 8 | Exchange deposit-address generation | No public-key derivation exists for ML-DSA/SLH-DSA; exchanges import a pre-generated, checksummed **address pool** exported from the cold signer and replenish it before exhaustion. |
| 9 | Exchange sweeping | With signature sharing per lock, reusing one deposit address per customer makes sweeps cheap (one signature per address per sweep); privacy trade-off documented. Without it, sweeps cost one signature per UTXO. |
| 10 | Pool payouts | Batched outputs (needs the output-limit change); payouts to vault addresses cost the pool nothing extra; reward consolidation benefits from signature sharing. |
| 11 | Mining rewards to a Vault | Allowed (it is just an output lock) but the wallet warns: every reward output is a separate expensive vault input later unless shared signatures apply. Recommend rewards to Main. |
| 12 | Hardware wallet | ML-DSA support is experimental on current devices; vault signing may take 1–2 minutes. Show progress and a do-not-disconnect notice; never present it as a hang. |
| 13 | Air-gapped signing | Vault witness ≈ 22 KB: use multi-frame QR or file transfer; verify the unsigned transaction hash on both devices. |
| 14 | Recovery on a new device | Phrase restores both accounts; discovery scans both suites with a gap limit; funds at an index beyond a long run of unused addresses can be missed, so complete recovery needs a backed-up record of issued indices or a full search of a bounded namespace; warn if a vault created under a separate phrase is missing. |
| 15 | Watch-only | Address-pool export for both accounts; watch-only never holds signing material. |
| 16 | Small vault balances / dust | Wallet blocks vault outputs below the vault minimum and offers consolidation explicitly; never auto-consolidates the vault. |
| 17 | Wrong network | HRP/Chain-ID mismatch is a hard error with a plain explanation. |
| 18 | Old wallet that does not know the vault version | Must refuse to send ("unsupported address type"), never fall back. |

## 4. Fees, minimums and consolidation (design proposal)

- **Vault minimum per output:** derived from the cost of later spending that output under the vault suite at a reference fee rate, combined with KIP-9 storage mass; displayed in the UI as a number, not an error code.
- **Cost display before depositing:** "Depositing costs X now; spending from the vault later costs about Y and takes about Z seconds on this device."
- **Consolidation:** suggested when the fee rate is low, always user-initiated for the vault; Main may offer an opt-in automatic policy.

## 5. Integrator checklist (design proposal)

1. Use the reference address library (Rust core or generated bindings/vectors) that accepts every approved address version and rejects unknown ones.
2. Validate HRP, version, length and checksum; never re-encode an address into another version.
3. Support withdrawals to Main addresses from launch and to Vault addresses from the Vault upgrade. The Vault is [planned for the first upgrade after launch](../OPEN_DECISIONS.md#owner-directions-of-18-december-2026-retained), not for genesis.
4. Generate deposit addresses from an imported address pool; monitor pool depletion.
5. Batch payouts within the published output limit; respect the vault minimum when paying vault addresses.
6. Sweep with shared signatures where available; publish a deposit minimum based on sweep cost.
7. Run a node and the reference indexer; do not trust a single RPC provider.

## 6. Honest limits

- A client-side "withdrawal delay" protects only against casual misuse, not a stolen key. Real cancel-to-recovery vaults need covenant rules, which are outside the current Stage B scope.
- The vault protects against the failure of one signature family or one verifier implementation; it does not protect against a compromised device, phishing or a stolen recovery phrase.
- Vault spends are slower and more expensive by design; the UI must say so before funds are deposited.

## 7. Measurements needed before freezing the UX

Signing time for ML-DSA-65 and SLH-DSA-SHA2-192s on current iOS/Android devices and on at least one hardware wallet; QR/file transfer size and time for vault witnesses; vault minimum at representative fee rates; usability test of the "Add to vault" and "Withdraw from vault" flows with non-technical users.
