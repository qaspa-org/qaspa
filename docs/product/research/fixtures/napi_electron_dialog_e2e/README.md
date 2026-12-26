# Research Devnet E2E with a real system dialog

These are the preserved files of a one-off spike, **not a wallet implementation**. `ui-main.cjs` creates a request automatically and, after two interactions with the dialog, sends a payment. Run only on an isolated Devnet node with known test keys and funds, in a separate directory and a separate Xvfb. Do not use real wallets, networks or funds. The XTest scripts control a display's window and must be run only inside a virtual display created for the test.

Actual results, versions and limitations: [report, §J](../../QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md). `ui-main.cjs` uses the real `dialog.showMessageBox` and a one-time token; the test seam `QASPA_TEST_DIALOG` is forbidden. The dialog contains the amount, the address and a **ceiling**, not the exact fee and change; it is composed by Electron main, not by Rust. The `type: 'none'` setting was necessary in the tested GTK environment; there `type: 'question'` crashed while loading an SVG.

`addon/` is a historical spike crate, not a project package; `lib.rs` is extended with a mandatory `QASPA_SPIKE_STORE` to isolate the wallet directory. Reproduction requires the corresponding historical Qaspa workspace and a separate build of this crate: the provided files do not by themselves contain the full sources and lockfile. The version of the original workspace is recorded in the original report, but the directory copied to the worker had no Git metadata for independent verification of the SHA.

The Python drivers are preserved exactly as run and contain the absolute path `/tmp/qaspa-dialog`; in another disposable environment it must be changed and the hashes recorded again. The parameters `ADDON`, `QASPA_SPIKE_STORE`, `QASPA_SPIKE_SECRET_FILE`, `SPIKE_USERDATA`, `NODE_URL` and `SPIKE_DIALOG_LOG` point to **new test** artifacts and localhost; secrets, wallet files, node data and binaries are not included in the repository. The test data of the earlier run is kept only in an isolated scratch directory on the worker.

## Separate preview

`addon/lib-preview.rs` and `addon/Cargo-preview.toml` are a second experimental version of the addon; when building, they are used as `src/lib.rs` and `Cargo.toml` of the historical spike crate. `verify-preview.cjs` compares two previews, the operation counter and the hash of the test wallet file; `ui-main-preview.cjs` passes the Rust values to the system dialog and after sending matches them against the actual operation. `drive_preview_dialogs.py` contains the same hardcoded scratch path. More details in [§K of the report](../../QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md). The unsigned preview does not reserve inputs and does not bind consent to the actual rebuild: this is only a Devnet experiment, not a safe interface for money payments.

## Isolated reorg

`reorg/` contains the observers, worker and loopback proxy that were used; `addon/lib-reorg.rs` adds to the preview version only RPC observation of the selected chain. The launch settings of the two nodes, the limits of the result and the hashes are in [§L of the report](../../QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md). The proxy is hardcoded to `127.0.0.1` and test ports; do not point it at real networks or other people's nodes. The wallet files and the state of the two chain copies are not included in the repository.

## Stop between rename and directory fsync

`rename/` contains a test pause in a copy of wallet-core, a SIGKILL supervisor, an `strace` check and recovery scripts; detailed results and limitations are in [§M of the report](../../QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md). The supervisor deliberately kills the process: use only a disposable Devnet environment with test wallets, separate paths and ports. The SIGKILL check does not model power loss.


## Origin of the current copy of the sources

The [source tree audit](source-audit/README.md) compares tracked files with a historical commit and preserves the list of differences, the research patches and a snapshot of the lockfile. It does not prove the state of the sources during builds already performed and is not a check of the current master.
