import { isValidKaspaAddressSyntax } from "../utils/kaspa";
import { isPQAddressCandidate, parsePQAddress } from "./pqAddress";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

// the shared Core corpus, not an explorer copy
const corpus = JSON.parse(readFileSync(resolve(__dirname, "../../../../testing/fixtures/pq_payment_v1.json"), "utf8"));
const profiles = JSON.parse(readFileSync(resolve(__dirname, "../../../../testing/fixtures/pq_address_profiles_v1.json"), "utf8"));

describe("parsePQAddress (Core corpus pq-payment-v1-r1)", () => {
  it("is the expected corpus", () => {
    expect(corpus.revision).toBe("pq-payment-v1-r1");
    expect(corpus.keys.length).toBeGreaterThan(0);
    expect(corpus.reject.addresses.length).toBeGreaterThan(0);
  });

  it("decodes every key address to its commitment; uniform uppercase normalizes", () => {
    for (const k of corpus.keys) {
      expect(parsePQAddress(k.address)).toEqual({ address: k.address, commitmentHex: k.commitment_hex });
      expect(parsePQAddress(k.address.toUpperCase())?.address).toBe(k.address);
      expect(isValidKaspaAddressSyntax(k.address)).toBe(true);
    }
  });

  it("rejects every corpus reject vector and legacy look-alikes", () => {
    for (const r of corpus.reject.addresses) {
      expect(parsePQAddress(r.text), r.reason).toBeNull();
      expect(isValidKaspaAddressSyntax(r.text), r.reason).toBe(false);
    }
    expect(parsePQAddress("qaspa:" + "q".repeat(61))).toBeNull();
    expect(parsePQAddress("")).toBeNull();
  });
});

describe("fixed PQ profile address vectors", () => {
  it("uses the independent reviewed profile corpus", () => {
    expect(profiles.revision).toBe("pq-address-profiles-v1-r1");
    expect(profiles.profiles).toHaveLength(2);
    expect(profiles.reject).toHaveLength(9);
    const qualification = JSON.parse(readFileSync(resolve(__dirname, "../../../../testing/fixtures/pq_testnet3.json"), "utf8"));
    expect(qualification.reject.length).toBeGreaterThan(0);
    for (const bad of qualification.reject) {
      expect(parsePQAddress(bad)).toBeNull();
      expect(isValidKaspaAddressSyntax(bad)).toBe(false);
    }
    for (const profile of [...profiles.profiles, qualification]) {
      expect(profile.addresses).toHaveLength(3);
      for (const sample of profile.addresses) {
        expect(sample.address.length).toBe(profile.hrp.length + 60);
        expect(isPQAddressCandidate(sample.address)).toBe(true);
        expect(parsePQAddress(sample.address)).toEqual({ address: sample.address, commitmentHex: sample.commitment_hex });
        expect(parsePQAddress(sample.address.toUpperCase())?.address).toBe(sample.address);
        expect(isValidKaspaAddressSyntax(sample.address)).toBe(true);
      }
    }
    for (const sample of profiles.reject) {
      expect(parsePQAddress(sample.text), sample.reason).toBeNull();
      expect(isValidKaspaAddressSyntax(sample.text), sample.reason).toBe(false);
    }
  });
});

it("does not attribute a foreign address to the indexed payment suite", () => {
  const qualification = JSON.parse(readFileSync(resolve(__dirname, "../../../../testing/fixtures/pq_testnet3.json"), "utf8"));
  const all = [...profiles.profiles, qualification];
  for (const source of all) {
    const address = source.addresses[0].address;
    for (const target of all) {
      const parsed = parsePQAddress(address.toUpperCase(), target.profile);
      expect(parsed?.address).toBe(source.profile === target.profile ? address : undefined);
    }
  }
});
