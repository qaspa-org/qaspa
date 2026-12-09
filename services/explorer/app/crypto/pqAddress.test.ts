import { isValidKaspaAddressSyntax } from "../utils/kaspa";
import { parsePQAddress } from "./pqAddress";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

// the shared Core corpus, not an explorer copy
const corpus = JSON.parse(readFileSync(resolve(__dirname, "../../../../testing/fixtures/pq_payment_v1.json"), "utf8"));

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
