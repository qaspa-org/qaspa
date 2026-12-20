# T32 storage experiments, 18-19 December 2026

Local research snapshot for Qaspa at 2985c982ce27937e74a0f509d73a0b0e0cab8a5b.
This branch preserves the node experiment and the separate measurement
sources together. It is only for research. Keep T32 and these benchmarks
out of release builds for both the operational Testnet and Mainnet.
Do not merge this branch into master. Review unrelated changes separately.
Cargo.toml paths have been changed from absolute workstation paths to relative
paths. Rust sources and Cargo.lock files are byte-for-byte copies. These crates
are standalone experiments. No workspace registration or activation is needed.

t32bench contains the reference store benchmark and t32flat the flat-store
prototype, including the Linux E1/E2 measurements. The measurements are
described in docs/product/research/STATE_COMMITMENT_AND_HASH_WIDTH_COMPARISON_2026-12-18.md
in research revision 5c29ce96e91d9eab9472a5e1b776c2279368db52, sections 8 and 9.
No node binaries, node data, host driver, or toolchain are included. The
proposed revisions in sections 9.5 and 9.6 are not qualified by this prototype.
Do not point a benchmark at a real database. Use disposable data only.
