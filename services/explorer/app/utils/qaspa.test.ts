import { COINBASE_SUBNETWORK, knownProfile, maturity, networkKind, outputKind, txKind } from "./qaspa";
import { describe, expect, it } from "vitest";

const pq = { script_public_key_type: "pubkey_mldsa_hash", script_version: 1 };

describe("network identity", () => {
  it("reads the kind from the node's network name", () => {
    expect(networkKind("qaspa-pq-devnet-1")).toBe("Devnet");
    expect(networkKind("qaspa-testnet-10")).toBe("Testnet");
    expect(networkKind("qaspa-mainnet")).toBe("Mainnet");
    expect(networkKind(undefined)).toBe("Unknown");
    expect(networkKind("something")).toBe("Unknown");
  });
  it("knows the maturity only of a known profile", () => {
    expect(knownProfile("qaspa-pq-devnet-1")?.coinbaseMaturityDaa).toBe(10);
    expect(knownProfile("qaspa-mainnet")).toBeUndefined();
  });
});

describe("classification", () => {
  it("a PQ output is exactly version 1 pubkey_mldsa_hash", () => {
    expect(outputKind(pq)).toBe("pq");
    expect(outputKind({ ...pq, script_version: 0 })).toBe("unknown");
    expect(outputKind({ script_public_key_type: "pubkey", script_version: 0 })).toBe("unsupported");
    expect(outputKind({ script_public_key_type: "non_standard" })).toBe("unknown");
  });
  it("an output without address or with stealth data is not called stealth in Stage B", () => {
    expect(outputKind({ script_public_key_type: "stealth", stealth_data: { view_tag: 1 } })).toBe("unknown");
  });
  it("a PQ payment needs every input resolved and every output PQ", () => {
    const input = { previous_outpoint_resolved: pq };
    expect(txKind({ subnetwork_id: "00".repeat(20), inputs: [input], outputs: [pq, pq] })).toBe("pq_payment");
    expect(txKind({ subnetwork_id: "00".repeat(20), inputs: [input, {}], outputs: [pq] })).toBe("unknown");
    expect(
      txKind({ subnetwork_id: "00".repeat(20), inputs: [input], outputs: [pq, { script_public_key_type: "pubkey" }] }),
    ).toBe("unknown");
    expect(txKind({ subnetwork_id: COINBASE_SUBNETWORK, inputs: [], outputs: [pq] })).toBe("mining_reward");
  });
  it("maturity follows utxoDaa + maturity <= virtual, and is unknown without data", () => {
    expect(maturity(100, 109, 10)).toBe("immature");
    expect(maturity(100, 110, 10)).toBe("mature");
    expect(maturity(100, undefined, 10)).toBeNull();
    expect(maturity(100, 110, undefined)).toBeNull();
  });
});
