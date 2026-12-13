import { config } from "../config";

/** The coin symbol shown next to every amount. */
export const COIN = "QASPA";

/**
 * Stage A privacy UI (Privacy menu, Stealth Outputs, Scan by View Tag, stealth tags and routes). Stage B is
 * transparent PQ payments, so it is off unless the build sets VITE_ENABLE_STEALTH=true; the code stays for Stage A.
 */
export const STAGE_A_PRIVACY = config.features.stealth;

export type NetworkKind = "Devnet" | "Testnet" | "Mainnet" | "Unknown";

/** The kind of network the node names itself (GET /ready coverage.network_name; pq-devnet-1 nodes say "kaspa-devnet"). */
export function networkKind(name: string | undefined): NetworkKind {
  const n = (name ?? "").toLowerCase();
  if (/devnet|simnet/.test(n)) return "Devnet";
  if (/testnet/.test(n)) return "Testnet";
  if (/mainnet/.test(n)) return "Mainnet";
  return "Unknown";
}

/** Consensus parameters of the profiles this explorer knows, by genesis hash (consensus/core/src/config/params.rs). */
const PROFILES: Record<string, { profile: string; coinbaseMaturityDaa: number }> = {
  // pq_devnet_params(); genesis: testing/fixtures/pq_genesis_reference.py
  "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8": {
    profile: "pq-devnet-1",
    coinbaseMaturityDaa: 10,
  },
  // pq_t32_devnet_params(); distinct controlled qualification profile, not Public Testnet.
  "38a51038d24a010826a6cf7cd714545759d08b5e3546aa4cc6e85884f3dbc9ef": {
    profile: "pq-t32-devnet-1",
    coinbaseMaturityDaa: 10,
  },
  // pq_testnet_params(); owner-selected first public Testnet candidate.
  "a8f7f78e8ab9724cd29624143ae29e02cf98d9046c24cd670214a9739ae7e2a8": {
    profile: "pq-testnet-1",
    coinbaseMaturityDaa: 1000,
  },
};

/** The profile of the indexed chain: known only when the index starts at a known genesis (GET /ready coverage). */
export const knownProfile = (coverage: { history_start_hash?: string; history_from_genesis?: boolean } | undefined) =>
  coverage?.history_from_genesis && coverage.history_start_hash ? PROFILES[coverage.history_start_hash] : undefined;

export const COINBASE_SUBNETWORK = "0100000000000000000000000000000000000000";

export interface ScriptLike {
  script_public_key_type?: string | null;
  script_version?: number;
  stealth_data?: unknown;
}

export type OutputKind = "pq" | "stealth" | "unsupported" | "unknown";

/**
 * A PQ output is exactly the supported compact payment contract output: script version 1, class pubkey_mldsa_hash (a
 * commitment to an ML-DSA-44 key, docs/protocol/PQ_PAYMENT_V1.md). Other known classes are not part of the Stage B
 * profile; anything else, including an output without an address, is unknown, never assumed private.
 */
export function outputKind(o: ScriptLike): OutputKind {
  const type = o.script_public_key_type ?? "";
  if (type === "pubkey_mldsa_hash" && o.script_version === 1) return "pq";
  if (STAGE_A_PRIVACY && o.stealth_data) return "stealth";
  if (["pubkey", "pubkey_ecdsa", "pubkey_mldsa", "script_hash"].includes(type)) return "unsupported";
  return "unknown";
}

export interface TxLike {
  subnetwork_id?: string;
  inputs?: Array<{ previous_outpoint_resolved?: ScriptLike | null }> | null;
  outputs?: ScriptLike[] | null;
}

export const isCoinbaseTx = (tx: TxLike) =>
  tx.subnetwork_id ? tx.subnetwork_id === COINBASE_SUBNETWORK : (tx.inputs ?? []).length === 0;

export type TxKind = "mining_reward" | "pq_payment" | "unknown";

/** PQ Payment only when every spent and every created output is a PQ output; a missing input resolution is unknown. */
export function txKind(tx: TxLike): TxKind {
  if (isCoinbaseTx(tx)) return "mining_reward";
  const inputs = tx.inputs ?? [];
  const outputs = tx.outputs ?? [];
  const pq = (s: ScriptLike | null | undefined) => !!s && outputKind(s) === "pq";
  if (inputs.length && outputs.length && inputs.every((i) => pq(i.previous_outpoint_resolved)) && outputs.every(pq))
    return "pq_payment";
  return "unknown";
}

/**
 * Coinbase maturity: a reward created at DAA score `utxoDaa` is spendable once utxoDaa + maturity <= the node's
 * virtual DAA score (the rule services/e2e-tests/live-chain/integrated.sh checks against the wallet). Unknown when the
 * profile, the reward's DAA score or the node's score is not known.
 */
export function maturity(
  utxoDaa: number | undefined,
  virtualDaa: number | undefined,
  maturityDaa: number | undefined,
): "immature" | "mature" | null {
  if (utxoDaa === undefined || virtualDaa === undefined || maturityDaa === undefined) return null;
  return utxoDaa + maturityDaa > virtualDaa ? "immature" : "mature";
}
