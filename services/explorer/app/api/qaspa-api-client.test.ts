import { afterEach, describe, expect, it } from "vitest";
import { api } from "./http";
import { getCirculatingSupply, getFeeEstimate } from "./qaspa-api-client";

const originalAdapter = api.defaults.adapter;
afterEach(() => { api.defaults.adapter = originalAdapter; });

describe("plain-text atomic supply", () => {
  for (const amount of ["9007199254740991", "9007199254740993", "9223372036854775807"]) {
    it(`preserves ${amount} through the Axios response transform`, async () => {
      api.defaults.adapter = async (config) => ({
        data: amount,
        status: 200,
        statusText: "OK",
        headers: { "content-type": "text/plain" },
        config,
      });
      expect(await getCirculatingSupply()).toBe(amount);
    });
  }

  it("rejects malformed atomic data instead of coercing it", async () => {
    api.defaults.adapter = async (config) => ({
      data: "1e18", status: 200, statusText: "OK", headers: {}, config,
    });
    await expect(getCirculatingSupply()).rejects.toThrow("Invalid sompi amount");
  });
});


describe("fee estimate availability", () => {
  it("does not offer an unavailable estimate as a recommendation", async () => {
    api.defaults.adapter = async (config) => ({
      data: JSON.stringify({ available: false, reason: "fee-estimate-unavailable" }),
      status: 200, statusText: "OK", headers: {}, config,
    });
    await expect(getFeeEstimate()).rejects.toThrow("fee-estimate-unavailable");
  });
});
