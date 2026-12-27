import { describe, expect, test } from "vitest";
import { formatOutputTotal, formatSompi, parseSompi, sompiToApproxKas } from "./sompi";

const MAX_SOMPI = 29_000_000_000n * 100_000_000n;

describe("parseSompi", () => {
  test("parses canonical decimal strings exactly", () => {
    expect(parseSompi("0")).toBe(0n);
    expect(parseSompi("1")).toBe(1n);
    expect(parseSompi("9007199254740993")).toBe(2n ** 53n + 1n);
    expect(parseSompi("2900000000000000000")).toBe(MAX_SOMPI);
    expect(parseSompi("18446744073709551615")).toBe(2n ** 64n - 1n);
  });

  test.each([
    "-1",
    "+1",
    "1.5",
    "1e3",
    "01",
    "00",
    " 1",
    "1 ",
    "",
    "0x10",
    "18446744073709551616",
  ])("rejects %j", (input) => {
    expect(() => parseSompi(input)).toThrow();
  });

  test("rejects non-strings", () => {
    expect(() => parseSompi(5 as unknown as string)).toThrow();
    expect(() => parseSompi(null as unknown as string)).toThrow();
    expect(() => parseSompi(undefined as unknown as string)).toThrow();
  });
});

describe("formatSompi", () => {
  test("formats exact KAS values and trims trailing zeros", () => {
    expect(formatSompi(0n)).toBe("0");
    expect(formatSompi(1n)).toBe("0.00000001");
    expect(formatSompi(100_000_000n)).toBe("1");
    expect(formatSompi(150_000_000n)).toBe("1.5");
    expect(formatSompi(MAX_SOMPI)).toBe("29000000000");
  });

  test("2^53+1 sompi is exact", () => {
    expect(formatSompi(parseSompi("9007199254740993"))).toBe("90071992.54740993");
  });

  test("u64 max is exact", () => {
    expect(formatSompi(2n ** 64n - 1n)).toBe("184467440737.09551615");
  });

  test("minDecimals pads and group inserts separators", () => {
    expect(formatSompi(0n, { minDecimals: 2 })).toBe("0.00");
    expect(formatSompi(123_456_789_012_345n, { group: true, minDecimals: 2 })).toBe("1,234,567.89012345");
    expect(formatSompi(MAX_SOMPI, { group: true, minDecimals: 2 })).toBe("29,000,000,000.00");
  });

  test("maxDecimals rounds half away from zero", () => {
    expect(formatSompi(123_456_789n, { minDecimals: 2, maxDecimals: 2 })).toBe("1.23");
    expect(formatSompi(99_500_000n, { minDecimals: 2, maxDecimals: 2 })).toBe("1.00");
    expect(formatSompi(MAX_SOMPI + 60_000_000n, { group: true, maxDecimals: 0 })).toBe("29,000,000,001");
  });

  test("signed deltas", () => {
    expect(formatSompi(150_000_000n, { signed: true, minDecimals: 2 })).toBe("+1.50");
    expect(formatSompi(-150_000_000n, { signed: true, minDecimals: 2 })).toBe("-1.50");
    expect(formatSompi(0n, { signed: true, minDecimals: 2 })).toBe("+0.00");
  });

  test("rejects invalid decimals", () => {
    expect(() => formatSompi(1n, { maxDecimals: 9 })).toThrow();
    expect(() => formatSompi(1n, { minDecimals: 3, maxDecimals: 2 })).toThrow();
  });
});

describe("sompiToApproxKas", () => {
  test("approximates whole and fractional KAS", () => {
    expect(sompiToApproxKas(150_000_000n)).toBe(1.5);
    expect(sompiToApproxKas(MAX_SOMPI)).toBe(29_000_000_000);
  });
});

describe("formatOutputTotal", () => {
  test("shows the event's own total exactly, also above 2^53 sompi", () => {
    expect(formatOutputTotal("2100000000")).toBe("21");
    expect(formatOutputTotal("9007199254741000000")).toBe("90,071,992,547.41");
  });

  test.each([null, undefined, "", "-1", "1.5", "18446744073709551616"])("%j is unknown, not an amount", (total) => {
    expect(formatOutputTotal(total)).toBeNull();
  });
});
