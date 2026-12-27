import { networkLabel } from "../../shared/live-ui/domain/snapshot";
import { COINBASE_SUBNETWORK, knownProfile, maturity, networkKind, outputKind, txKind } from "./qaspa";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const pq = { script_public_key_type: "pubkey_mldsa_hash", script_version: 1 };

describe("network identity", () => {
  it("reads the kind from the node's network name", () => {
    expect(networkKind("kaspa-devnet")).toBe("Devnet");
    expect(networkKind("qaspa-testnet-10")).toBe("Testnet");
    expect(networkKind("qaspa-mainnet")).toBe("Mainnet");
    expect(networkKind(undefined)).toBe("Unknown");
    expect(networkKind("something")).toBe("Unknown");
  });
  it("knows the maturity only of a known profile", () => {
    const genesis = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8";
    expect(knownProfile({ history_start_hash: genesis, history_from_genesis: true })?.coinbaseMaturityDaa).toBe(10);
    expect(knownProfile({ history_start_hash: genesis, history_from_genesis: false })).toBeUndefined();
    expect(knownProfile({ history_start_hash: "00".repeat(32), history_from_genesis: true })).toBeUndefined();
    const vectors = JSON.parse(readFileSync(resolve(__dirname, "../../../../testing/fixtures/pq_address_profiles_v1.json"), "utf8"));
    expect(vectors.revision).toBe("pq-address-profiles-v1-r1");
    expect(vectors.profiles).toHaveLength(2);
    const qualification = JSON.parse(readFileSync(resolve(__dirname, "../../../../testing/fixtures/pq_testnet3.json"), "utf8"));
    for (const candidate of [...vectors.profiles, qualification]) {
      expect(knownProfile({ history_start_hash: candidate.genesis_hash, history_from_genesis: true })).toEqual({
        profile: candidate.profile,
        coinbaseMaturityDaa: candidate.profile === "pq-devnet-1" ? 10 : 1000,
      });
      expect(knownProfile({ history_start_hash: candidate.genesis_hash, history_from_genesis: false })).toBeUndefined();
    }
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

describe("the label of the live graph", () => {
  it("names the network of the chain that is shown, and no network for an unknown chain", () => {
    expect(networkLabel("1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8")).toBe("Devnet");
    expect(networkLabel("b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4")).toBe("Testnet");
    expect(networkLabel("0".repeat(64))).toBeUndefined();
    expect(networkLabel(undefined)).toBeUndefined();
  });
});
