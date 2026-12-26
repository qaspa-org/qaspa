# Stealth RPC: index by script version

## Context
- RPC `get_utxos_by_script_version` is already implemented and returns a cursor.
- The current implementation in `DbUtxoSetByScriptPublicKeyStore::get_utxos_by_script_version` walks all records in sequence and filters by `version`.
- This is acceptable as a fallback, but on large UTXO sets the time is linear in the total number of UTXOs, not in the number of UTXOs with the required script version.

## Goal
Select by `script_version` with a real index, so that only the required records are visited.

### Options
1. **Prefix keys**: extend the `UtxoEntryFullAccessKey` key so that `CachedDbAccess::seek_iterator` accepts a bucket of the form `[version || script_len || script]`, and start the iterator at the right prefix. This needs:
   - Keeping the raw key from the cursor (`cursor_key` is already passed).
   - Passing a bucket with a fixed part (`version` + `script_len`) and using `seek_iterator(Some(bucket), Some(cursor_key), ...)`.
2. **Separate index**: add a store `ScriptVersionIndex` with the layout `version -> Vec<(ScriptPublicKey, Outpoint)>`. Write to it on every UTXO update. Writes cost more, but reads are even faster.

### Minimal plan (option 1)
1. Implement a utility that builds a bucket for a given version without the full script (for example `[version_le, 0u64]`).
2. In `DbUtxoSetByScriptPublicKeyStore::get_utxos_by_script_version` replace `iterator()` with `seek_iterator(Some(bucket), ...)`.
3. Make the cursor hold the full key (already done) and pass that key as `seek_from` in the next request.
4. Run `cargo check -p kaspa-utxoindex -p kaspa-rpc-service`, write an integration test that checks wallet recovery with a lot of data (mocking is possible).

### Risks / checks
- The bucket for a version must match the layout that `ScriptPublicKeyBucket` builds.
- Check that `cursor_key` is never empty (leave `None` for the first request, otherwise a restart is impossible).
- Remember the `limit+1` page in RPC (already done); tests should cover this instead of manual checks.

> TODO: when we decide to continue with production optimisation, use this document as the starting point and update the progress.***

