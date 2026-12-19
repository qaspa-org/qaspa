# Qaspa TypeScript wallet: recorded owner direction and research summary

**Date:** 19 December 2026. **Status:** research evidence and recorded owner context, not a decision. Owner decisions on any item below still require Decision Register entries. This note adds no D-item, package, CI gate, consensus field or implementation branch.

## 1. Owner direction (recorded as context)

From the owner's messages of 19 December 2026:

- The new wallet is written in TypeScript: web, React Native mobile and Electron desktop, with maximum code reuse.
- The Flutter wallet is to be frozen/deprecated and deleted later. This is **not yet executed**.
- The explorer is not touched now. Note only: TS 5.7 needs TS >= 7.0.2.
- Live module updates apply only to UI plugins. Signing and keys live only in the Rust core. Trusted screens (send confirmation, backup, mnemonic) are not replaceable by plugins.
- Mobile live updates are disabled by default behind a flag (store policy). A temporary static fallback is to be recorded in an ADR.
- The plugin SPI is universal, not wallet-specific.

## 2. Research findings summary

Details and source labels are in the six reports below. Facts, opinions and unverified items are separated inside each report.

| Topic | Finding |
|---|---|
| T3 Code | Shares logic and contracts across clients but duplicates UI. Report: [T3 code architecture](QASPA_TS_WALLET_T3_CODE_ARCHITECTURE_2026-12-19.md). |
| Cross-platform | No framework gives one production-quality UI on five platforms. React Native desktop is not ready. Recommended architecture A: headless TS core + ports + Rust core with wasm/napi/RN bindings, UI per platform with shared tokens, shared screens where cheap. Report: [cross-platform sharing](QASPA_TS_WALLET_CROSS_PLATFORM_SHARING_2026-12-19.md). |
| Native ports | Thin ports per capability plus one adapter per runtime. Report: [wallet native ports](QASPA_TS_WALLET_WALLET_NATIVE_PORTS_2026-12-19.md). |
| Styling | Hybrid with shared generated tokens. react-strict-dom is not ready (0.0.55, few commits). Unistyles carries single-maintainer risk. Report: [styling stack](QASPA_TS_WALLET_STYLING_STACK_2026-12-19.md). |
| Plugin order | Owner-defined phases, optional after/before inside a phase, deterministic toposort, a placement field in the envelope. Typed refs and owner-prefixed ids. A ContributionGuard for failure isolation. Report: [order, registry, isolation](QASPA_TS_WALLET_PLUGIN_SLOT_ORDER_REGISTRY_ISOLATION_2026-12-19.md). |
| Slot DX | Industry comparison of contribution points at scale. Report: [slot DX](QASPA_TS_WALLET_SLOT_DX_INDUSTRY_2026-12-19.md). |

## 3. Open questions for the owner

1. Id separator: `/` or `#`.
2. Placement in the envelope: does it require schemaVersion 3?
3. Is user layout customization in scope for the MVP?
4. PQ signature speed spike in WASM and on mobile.
5. Which security promises the web wallet may make (browsers cannot give hardware-protected seed storage).
