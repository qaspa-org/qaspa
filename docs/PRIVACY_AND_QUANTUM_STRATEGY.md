# Privacy & Quantum Resistance Strategy

> **Historical strategy document — not the normative Genesis v1 specification.** Some sections below describe classical ECC/Schnorr delegation and stealth spending, and the older "Privacy by Default" framing. These must not be treated as post-quantum-safe Genesis v1 behavior. The current product scope is defined in [Qaspa Genesis v1 MVP](product/QASPA_MVP.md); the one-time PQ receiver-invoice proposal is tracked in [PR #19](https://github.com/qaspa-org/qaspa/pull/19). On 5 December 2026 the owner accepted **Stage B first: transparent PQ payments**, followed by **Stage A: optional receiver unlinkability with transparent amounts on the same chain**. The shared PQ contract is required in B; invoice privacy is a later qualification gate. Remaining cryptographic details require review, and A cannot erase B-era public history. Do not enable or market legacy classical stealth as PQ-safe.

## Overview

For the current implementation sequence, use the [execution map and phase plans](product/README.md) and [B-to-A compatibility contract](product/UPGRADE_COMPATIBILITY.md). The first A release must reuse B's shared payment/reward format, signing and relay rules; this historical document does not authorize a different consensus or recovery model.

Our goal is to build a high-performance DAG (based on Kaspa) that offers **Quantum Resistance** and **Privacy by Default**, without sacrificing the high TPS and low latency characteristics of the protocol.

### MLDSA master plan reference
- Detailed plan for Phase 2 (master key, anchor, delegation): `docs/plans/phase2/Phase2_MLDSA_master_key.md`.
- Wallet flag `enable_mldsa_master` (see `wallet/core/src/settings.rs`) controls auto-derivation/storage of the MLDSA master; default is `true`, can be disabled in test/dev.
- **Iteration 8 status:** the consensus flag `mldsa_master_activation` controls activation of the master root (enabled on dev/sim/test/mainnet); RPC `GetServerInfo` reports `mldsa_master_enabled` and `mldsa_master_activation_daa` (`0` for `always`), and the wallet shows the network status and warns about mismatches.

## The "Smart" Architecture: Hybrid Approach

Instead of using heavy Post-Quantum (PQ) signatures for every transaction (which would kill throughput), we adopt a tiered key management and privacy approach.

### 1. Quantum Resistance: The "Master & Commander" Model
**Problem:** Pure Post-Quantum signatures (like MLDSA/Dilithium) are large (~2.5KB - 5KB). Using them for every transaction reduces TPS by 10-20x and bloats the chain.
**Solution:** **Hierarchical Deterministic PQ + Ephemeral Keys.**

*   **Master Key (Root of Trust):** Users generate a cold MLDSA (Dilithium) keypair. This is their long-term identity/vault.
*   **Ephemeral Keys (Daily Driver):** The Master Key is used *only* to authorize/delegate permissions to lightweight, standard ECC keys (Schnorr/Ed25519).
    *   Or, even better: **One-Time Keys (Stealth Addresses)** are derived mathematically. The Master Key is never exposed to the network for daily spending.
*   **Forward Secrecy:** Since keys are one-time (or short-lived), even if a Quantum Computer breaks the current ephemeral key, past transactions remain secure, and the Master Key remains hidden (hashed).

### 2. Receiver Privacy: Stealth Addresses
**Goal:** Hide *who* is receiving money.
**Mechanism:**
*   Sender uses the Recipient's Public Master Key to generate a unique, random one-time address (`P_temp`) for the transaction.
*   To the outside world, `P_temp` looks like random noise. Only the Recipient can mathematically derive the private key for `P_temp` and spend the funds.
*   **Benefit:** Complete unlinkability of addresses. A user has one public ID, but millions of unlinked addresses on-chain.

### 3. Mobile Performance: View Tags
**Problem:** With Stealth Addresses, a wallet doesn't know which transactions belong to it. It must try to decrypt *every* transaction in a block, which drains mobile battery.
**Solution:** **View Tags (1 byte).**
*   Sender calculates a shared secret `S` and adds `Tag = Hash(S)[0]` to the transaction.
*   Recipient's phone calculates the expected Tag. If it doesn't match the transaction's Tag, it skips it immediately.
*   **Result:** Reduces CPU load by ~256x, making mobile syncing fast again.

## Roadmap to "Monero-Level" Privacy (Future)
To achieve full anonymity (hiding Sender and Amounts), we plan to implement:

1.  **Sender Anonymity:** **Curve Trees** (Next-gen replacement for Ring Signatures).
    *   Allows proving membership in the set of all UTXOs without revealing which one is being spent.
    *   Unlike Ring Signatures, scales with log(N) and supports efficient pruning.
2.  **Amount Privacy:** **Confidential Transactions (Bulletproofs++ / BP++)**.
    *   Hides transaction amounts using Pedersen Commitments and Range Proofs.
3.  **Performance Optimization:** **Batch Verification**.
    *   Verifying proofs in parallel (batches of 100-1000) to keep DAG sync speed high.
