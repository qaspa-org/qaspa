# Stealth View Tags Roadmap

Goal: close the critical gaps for the devnet integration of stealth accounts: historical scanning and streaming delivery of view tags. The plan is meant for senior+ engineers and names the exact files, structures and checks.

---

## 1. RPC `get_block_view_tags` (historical access): ✅ done

### 1.1. Scope and API
- **Purpose:** a light client must be able to get all stealth outputs of one block without downloading the whole block/txlist.
- **Request parameters:** `block_hash` (or `block_blue_score` in the future; the hash is enough for the MVP).
- **Response:** an array of `RpcStealthOutputInfo { transaction_id, output_index, view_tag, destination_pubkey }` + metadata (hash, daa_score).

### 1.2. Exact changes
| File | Action |
|------|----------|
| `rpc/core/src/model/message.rs` | Add `GetBlockViewTagsRequest/Response`, `RpcStealthOutputInfo`. Implement (de)serialisation in the style of the other RPCs. |
| `rpc/core/src/api/rpc.rs` | Add the methods `get_block_view_tags` / `_call`. Respect the safe-mode limits (as in `get_block`). |
| `rpc/service/src/service.rs` | Implement the handler: 1) check `utxoindex`? **No**, consensus is enough. 2) load the block (`session.async_get_block`). 3) For every tx/output, if `script_public_key.version() == STEALTH_SCRIPT_VERSION`, call `kaspa_txscript::extract_stealth_output`. 4) Collect `view_tag` and `destination_pubkey` (32 bytes) + tx hash + index. 5) Return `GetBlockViewTagsResponse`. |
| `rpc/grpc` + `rpc/wrpc` | Add the new methods (proto/stub). wRPC: update client/server + wasm bindings. |

### 1.3. Core pseudocode
```rust
fn extract_stealth_outputs(block: &Block) -> Vec<RpcStealthOutputInfo> {
    block.transactions.iter().flat_map(|tx| {
        tx.outputs.iter().enumerate().filter_map(move |(idx, out)| {
            if out.script_public_key.version() != STEALTH_SCRIPT_VERSION {
                return None;
            }
            let ephem = extract_stealth_output(out.script_public_key.script()).ok()?;
            Some(RpcStealthOutputInfo {
                transaction_id: tx.id(),
                output_index: idx as u32,
                view_tag: ephem.view_tag,
                destination_pubkey: ephem.destination_pubkey.serialize(),
            })
        })
    }).collect()
}
```

### 1.4. Tests / validation
1. **Unit:** `extract_stealth_outputs_from_block` is covered by serialisation tests in `rpc/core`.
2. **Integration:** an e2e scenario in `testing/integration` confirms that the RPC response is correct.
3. **Backwards compatibility:** the serializer version is bumped; old clients ignore the new field.

---

## 2. Streaming view tags (`BlockAddedNotification`): ✅ done

### 2.1. Goal
Lower the latency for clients → as soon as a block appears, the client can get its view tags without an RPC request. This follows the existing pattern `include_accepted_transaction_ids`.

### 2.2. Changes by layer
| Layer | Details |
|------|--------|
| **RPC model** | Extend `NotifyBlockAddedRequest` with the flag `include_stealth_outputs`. Add `stealth_outputs: Option<Vec<RpcStealthOutputInfo>>` to `BlockAddedNotification` (the same structure as in item 1). |
| **Notify service (`rpc/service/src/service.rs`)** | When building `BlockAddedNotificationPayload`, compute `stealth_outputs` exactly once (reuse the function from item 1). If the subscriber did not ask for the data → set `None`. |
| **Kaspa notify crate** | Keep the flag `include_stealth_outputs` in `BlockAddedSubscription`. Change `Notification::apply_block_added_subscription` so that it removes the field for clients that did not subscribe to it (as with accepted tx ids). |
| **wRPC / gRPC** | Update the schemas (`block_added` event), add the field and an optional flag to the subscribe commands. |
| **WASM bindings** | Export the new field through `wasm_bindgen`. |

### 2.3. Generation algorithm
1. `request.include_stealth_outputs` is parsed into `BlockAddedSubscription`.
2. On a `block_added` event:  
   a. The block is passed to the helper `extract_stealth_outputs`.  
   b. The result is either saved in `Arc<Vec<_>>` or skipped (if no subscriber asked for it).  
   c. Every subscriber gets a copy of `BlockAddedNotification` with `stealth_outputs = Some(data)` or `None`.  
3. The client checks the field and updates its local view tag cache.

### 2.4. Tests
1. **Notify unit:** `BlockAddedSubscription` is covered by unit tests (including `test_block_added_mutation` / `test_block_added_compounding`).
2. **Integration:** `testing/integration/src/stealth_flow.rs` contains `test_block_added_stealth_outputs` and `test_block_added_without_stealth_outputs`.
3. **Perf:** `Arc<Vec<_>>` is reused for all subscribers; nothing is computed twice.

---

## 3. TODO (postponed)
- **BIP-158 Compact Block Filters**: a heavy project (Golomb-Rice, a separate index). Postpone it until this becomes a bottleneck of the network. Add it to this task after the devnet check and streaming view tags are finished.

> NB: after items 1–2 are implemented, update their status in this document.***

