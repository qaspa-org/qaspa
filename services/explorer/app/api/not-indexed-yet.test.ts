import { AxiosError, type AxiosResponse } from "axios";
import { describe, expect, it } from "vitest";
import { isNotIndexedYet } from "./not-indexed-yet";

const failed = (status: number) =>
  new AxiosError("failed", undefined, undefined, undefined, { status } as AxiosResponse);

describe("a block or a transaction from the live feed", () => {
  it("is asked for again for a few seconds when the index does not have it", () => {
    expect(isNotIndexedYet(0, failed(404))).toBe(true);
    expect(isNotIndexedYet(7, failed(404))).toBe(true);
    expect(isNotIndexedYet(8, failed(404))).toBe(false);
  });

  it("is not asked for again after another answer", () => {
    for (const error of [failed(400), failed(429), failed(503), new Error("offline")])
      expect(isNotIndexedYet(0, error)).toBe(false);
  });
});
