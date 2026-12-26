# Historical copy of the sources: verification and limits

This is a read-only audit of the **current state** of a separate research source tree; it does not change the product and does not prove exactly which files went into the previously built binary. The full result is [source-tree-audit.json](source-tree-audit.json), the interpretation is §S of [the report](../../../QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md).

Git blob IDs and the executable bit of 4091 tracked files were compared against commit `2e192a3823e817d679e22849c162edc5b1bb5af2`. 4086 matched; 5 differed. The new untracked spike crate, cache contents, temporary files and the state of the source tree during the earlier build are not covered by this.

- `Cargo.toml.patch` adds only `spike/napi-wallet` to the workspace.
- `wallet_core_src_wallet_mod.rs.patch` contains an experimental fix for stopping the watcher and conditional diagnostics; `wallet_core_src_utxo_processor.rs.patch` contains stop diagnostics.
- The separate [`../stages/wallet-fault-injection.patch`](../stages/wallet-fault-injection.patch) corresponds to the current research pause points in `wallet.rs`; the copy of the file saved before injection matched the Git blob of the source revision.
- `Cargo.lock` is a snapshot of the modified lockfile at the time of the audit. It includes the addon's dependencies; it is not proven that this lockfile was used byte-for-byte by all previous builds.

All four source patches were checked with `patch -p1 --dry-run` on the extracted files of the stated commit. To repeat the audit, first get the manifest **from your own Git repository** and compare it with a disposable copy of the sources:

```sh
SPIKE_DIR=/absolute/path/to/disposable/scratch
SPIKE_SOURCE=/absolute/path/to/disposable/source-tree
mkdir -p "$SPIKE_DIR"
git ls-tree -r -z --full-tree 2e192a3823e817d679e22849c162edc5b1bb5af2 > "$SPIKE_DIR/tree.z"
python3 audit_git_tree.py "$SPIKE_DIR/tree.z" "$SPIKE_SOURCE" \
  --reference 2e192a3823e817d679e22849c162edc5b1bb5af2 > "$SPIKE_DIR/audit.json"
```

The utility only reads files and uses SHA-1 in the Git blob format to compare object identifiers; it does not read wallet secrets and does not process untracked files. Do not specify a user profile or a directory with private data as the source tree. For a new study, do not carry the experimental patches into the working product: apply them only in a separate copy, document the result and re-check the needed target revision.
