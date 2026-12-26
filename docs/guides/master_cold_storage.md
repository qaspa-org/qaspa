# Cold storage for the MLDSA master: offline delegation of stealth branches

## 1. Concept

- The **master** is kept offline and signs delegations. The anchor (`master_anchor`) is `BLAKE2b-256("mldsa-anchor" || master_pubkey_bytes)`: here the domain string is hashed before the key bytes.
- **Delegation** = the master's signature over a stealth branch header (`DelegationRecordHeaderV1`): anchor, account_id, spend/scan pubkey, DAA window, nonce, status.
- **Request/Response**: `delegation_request.json` (unsigned request) → offline signing → `delegation_response.json` (the same, with signatures).
- **Checksum**: `request_id` is a keyed BLAKE2b hash with a 32-byte output. Take the Borsh body of the request, keep its 32-byte `request_id` field and set it to zero. Hash these bytes with the domain string `mldsa-delegation-request` as the BLAKE2b **key**, not as a prefix. The offline side must recompute and compare it (`calc_request_id` in `wallet/core/src/message.rs`).

## 2. The "first delegation" flow (online → offline → online)

1) **Online (network available)**
   - Prepare the delegation headers (the stealth account is already bound to the master).
   - Build the request:
     - API: `wallet.buildMasterDelegationRequest(...)` (WASM/FFI equivalents exist).
     - CLI: for now the main flow goes through the API/SDK; the CLI is meant for offline signing and apply.
   - Save `delegation_request.json` or show a QR code.

   Example request:
   ```json
   {
     "version": 1,
     "masterAnchor": "a1b2c3d4...",
     "masterLevel": 2,
     "networkId": "simnet",
     "createdAtUnixtime": 1730000000,
     "delegations": [
       {
         "version": 1,
         "anchor": "a1b2c3d4...",
         "accountId": "stealth:abcd1234",
         "spendPubkey": "001122...",
         "scanPubkey": "334455...",
         "validFromDaa": 1000000,
         "validUntilDaa": 1100000,
         "nonce": 1,
         "status": "active"
       }
     ],
     "requestId": "cafebabe..."
   }
   ```

2) **Offline (air-gapped, no RPC)**
   - Import `delegation_request.json`.
   - Check `request_id`, `network_id`, `master_anchor` on the device screen.
   - Sign:
     - CLI: `wallet master sign-delegation --input deleg.json --out deleg_signed.json`
     - API: `wallet.signMasterDelegationRequest(...)`
   - Output: `delegation_response.json` with signatures.

   Example response:
   ```json
   {
     "version": 3,
     "masterAnchor": "a1b2c3d4...",
     "masterLevel": 2,
     "requestId": "cafebabe...",
     "authorizationSignature": "base64_mldsa_authorization_sig",
     "delegations": [
       {
         "version": 1,
         "anchor": "a1b2c3d4...",
         "accountId": "stealth:abcd1234",
         "spendPubkey": "001122...",
         "scanPubkey": "334455...",
         "validFromDaa": 1000000,
         "validUntilDaa": 1100000,
         "nonce": 1,
         "status": "active",
         "signature": "base64_mldsa_sig"
       }
     ]
   }
   ```

3) **Online (apply)**
   - CLI: `wallet master apply-delegation --request deleg.json --response deleg_signed.json`
   - API: `wallet.applyMasterDelegationResponse(...)`
   - Before writing, the wallet verifies the master's signature over the keyed BLAKE2b-256 hash of `request_id`, using the key `mldsa-delegation-authorization-v3`. The request ID binds the exact network (including its suffix), master identity, timestamp and all delegation headers. Individual record signatures and nonce checks remain in place.
   - Sign older requests again after upgrading both sides: responses with versions 1 and 2 cannot be imported. Stored records need no migration. The `--force-network-mismatch` flag does not disable request authorization verification.

## 3. Rotation and revocation

- Rotation = a new delegation with a larger `nonce`; the old one can have the status revoked or expired.
- Revocation: a signature with `status = revoked { revoked_daa }`, `nonce = prev_nonce + 1`; when it is applied, the wallet removes the active delegation from the stealth account.
- UX: always show the DAA window and the anchor, and require explicit confirmation. Use the `--force-network-mismatch` flag between testnet and mainnet only deliberately.

## 4. Checklist and risk model

- **File validation:** recompute `request_id`; reject any field mismatch. Check `network_id` and `master_anchor`.
- **Storage:** the files do not reveal the seed but show the delegation structure. Keep them apart from the seed and do not publish them.
- **Signing:** keep the master on an offline device; do not write the seed to disk; use Zeroizing (already done in core).
- **Repeats:** `request_id` identifies the session; importing it again is allowed if the content is the same, otherwise it is a conflict error.
- **Sizes:** large batches (more than 32 delegations) may not fit into one QR code; split them or use a file/USB.
- **Native FFI:** hardware devices and desktop browsers can use `kaspa_wallet_mldsa_delegation_request_summary`, `kaspa_wallet_mldsa_delegation_response_summary`, `kaspa_wallet_mldsa_delegation_sign[_ex]`, `kaspa_wallet_mldsa_delegation_apply[_ex]` (JSON in/out); the `_ex` versions take the `force_network_mismatch` flag.

## 5. Quick commands (CLI)

- Sign offline:  
  `wallet master sign-delegation --input deleg.json --out deleg_signed.json`
- Apply online:  
  `wallet master apply-delegation --request deleg.json --response deleg_signed.json`
- Help:  
  `wallet master help`

