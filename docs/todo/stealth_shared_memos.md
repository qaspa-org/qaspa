# Stealth Shared Memos / Local Notes Split

The goal is to add a second type of note to the wallet:  
1) **Local** (as now): stored only in `TransactionRecord.note`.  
2) **Shared**: encrypted with the shared secret of the stealth output and sent in the transaction itself, so that the recipient sees the text right after scanning.

This document fixes the engineering scope and the checklist for the implementation.

---

## 1. Format and cryptography (kaspa_stealth + kaspa_txscript)
- [ ] Define a new domain hash `StealthMemoKey`: `memo_key = Hash("StealthMemo", S)` where `S = r·PrivScan`.
- [ ] Add the structure `StealthMemoPayload { len (u8), bytes (<=32) }`.
- [ ] Extend `EphemeralOutput` → store an optional `memo` tail, update `to_bytes()/from_slice`.  
  Compatibility is required: if `len == 0`, the behaviour is exactly the same as the current `[R | tag | P_dest]`.
- [ ] In `pay_to_stealth()` and `extract_stealth_output()` allow scripts of length `STEALTH_OUTPUT_SIZE + memo_len + 1`.
- [ ] `kaspa_txscript::ScriptClass::Stealth`: return `TxScriptError` if the memo is damaged (len>32 or a truncated output).
- [ ] Tests: `crypto/stealth/tests/property_tests.rs`, `crypto/txscript/tests/stealth_transactions.rs`: add cases with a memo.

## 2. Sending (wallet/core)
- [ ] Add `shared_memo: Option<Vec<u8>>` to `PendingTransaction` / `GeneratorSettings`.
- [ ] In `StealthChangeCreator::create_output()` (file `wallet/core/src/tx/generator/stealth_change.rs`) pass the memo to `create_stealth_output_with_memo`.
- [ ] Minimal AEAD: Pseudocode  
  ```rust
  let key = memo_key(shared_secret);
  let ciphertext = xor(key, memo); // or XChaCha20Poly1305 with a fixed chunk length of 32
  ```
  State in the code that the length is limited to 32 bytes for now.
- [ ] JS/WASM API: allow a memo in `transactions_send` (a new argument in `TransactionsSendArgs`).

## 3. Receiving / scanning
- [ ] After `scan_output`, `StealthUtxoHandler::try_claim_utxo` reads the memo tail, computes `memo_key` and decrypts.
- [ ] Save the result in `UtxoContext.metadata.shared_memo` → it gets into `TransactionRecord` after a full synchronisation.
- [ ] On a decryption error (broken payload) do not fail: log it and ignore that memo, but accept the UTXO itself.

## 4. Storage and API
- [ ] Extend `TransactionRecord` / `TransactionRecordT` with the field `sharedNote: Option<String>` (WASM types, serde).
- [ ] New storage methods: `store_transaction_shared_note` in `fsio.rs` and `indexdb.rs`.
- [ ] `TransactionsDataGetResponse` fills `shared_note` automatically on reading.
- [ ] Add an explicit `transactions_replace_shared_note` call (the counterpart for manual changes, if the user wants to edit the text locally).

## 5. UI/SDK
- [ ] Show two areas: "My note" (editable) and "Sender's note" (read-only).
- [ ] State the 32-byte limit and the encryption clearly in the REST/CLI documentation.

## 6. Testing
- [ ] Unit:  
  - `StealthSecretKey::memo_key_roundtrip` (encrypt/decrypt).  
  - `TransactionRecord` serde with the new field.
- [ ] Integration: `testing/integration/src/stealth_flow.rs`, end-to-end: the sender writes a memo, the recipient sees the decrypted text, the local note stays empty.
- [ ] Regression: make sure that old outputs (without a memo) are still scanned correctly and do not break serialisation.

## 7. Open questions
1. Should a memo >32 bytes be allowed (it would need fragmentation or a move to OP_RETURN)? The limit stays for now.
2. Should the memo appear in RPC (`get_block_view_tags` / `BlockAddedNotification`)? Technically possible, but it raises the risk of a leak. This is a product decision.

As each part is finished, update its status in this document.

