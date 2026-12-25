import { describe, expect, it } from "vitest";
import type { ActivityTransaction } from "../../shared/live-ui/domain/snapshot";
import { reconcileMiningPayout } from "./miningPayout";

const row = (id: string, accepted: boolean | null = true, outputTotalSompi: string | null = "9007199254741000"): ActivityTransaction =>
  ({ id, kind: "mining_reward", accepted, outputTotalSompi, timestampMs: "1700000000000" });

describe("last accepted mining payout", () => {
  const accepted = reconcileMiningPayout("chain-a", null, [row("r")])!;
  it("preserves the exact indexed amount and identity", () => {
    expect(accepted).toEqual({ identity: "chain-a", id: "r", sompi: "9007199254741000" });
  });
  it("retains a reward that merely leaves the bounded feed", () => {
    expect(reconcileMiningPayout("chain-a", accepted, [])).toBe(accepted);
    expect(reconcileMiningPayout("chain-a", accepted, undefined)).toBe(accepted);
    expect(reconcileMiningPayout("chain-a", accepted, [row("r", null)])).toBe(accepted);
  });
  it("clears an explicitly rejected reward and permits a replacement", () => {
    expect(reconcileMiningPayout("chain-a", accepted, [row("r", false)])).toBeNull();
    expect(reconcileMiningPayout("chain-a", accepted, [row("r", false), row("s")])?.id).toBe("s");
  });
  it("never retains across chain identities or invents missing amounts", () => {
    expect(reconcileMiningPayout("chain-b", accepted, [])).toBeNull();
    expect(reconcileMiningPayout(undefined, accepted, [row("r")])).toBeNull();
    expect(reconcileMiningPayout("chain-a", null, [row("r", true, null)])).toBeNull();
  });
});
