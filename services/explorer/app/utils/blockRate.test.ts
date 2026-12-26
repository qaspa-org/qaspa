import { blockRateText, createRateMeter } from "./blockRate";
import { describe, expect, test } from "vitest";

const S = 1000;

describe("block rate", () => {
  test("counts only the last 30 seconds", () => {
    const meter = createRateMeter();
    meter.connected(0);
    for (let t = 100; t <= 60 * S; t += 100) meter.block(t); // 10 per second
    expect(blockRateText(meter.read(60 * S))).toBe("10.0");
    // blocks stop: the rate falls and reaches zero instead of keeping its last value
    expect(blockRateText(meter.read(75 * S))).toBe("5.0");
    expect(meter.read(90 * S)).toEqual({ kind: "rate", perSecond: 0 });
  });

  test("zero is claimed only after a whole window without blocks", () => {
    const meter = createRateMeter();
    meter.connected(0);
    expect(meter.read(1 * S)).toEqual({ kind: "measuring" });
    expect(meter.read(29 * S)).toEqual({ kind: "measuring" });
    expect(blockRateText(meter.read(30 * S))).toBe("0.0");
  });

  test("a lost feed is unavailable, and measuring starts again after it returns", () => {
    const meter = createRateMeter();
    expect(meter.read(0)).toEqual({ kind: "unavailable" });
    meter.connected(0);
    for (let t = 1; t <= 10; t++) meter.block(t * S);
    expect(blockRateText(meter.read(10 * S))).toBe("1.0");
    meter.disconnected();
    meter.block(11 * S);
    expect(blockRateText(meter.read(12 * S))).toBe("Unavailable");
    meter.connected(100 * S);
    expect(blockRateText(meter.read(101 * S))).toBe("Measuring...");
    meter.block(102 * S);
    meter.block(103 * S);
    expect(blockRateText(meter.read(104 * S))).toBe("0.5");
  });
});
