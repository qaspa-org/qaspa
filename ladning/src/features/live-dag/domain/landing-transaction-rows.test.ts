import { describe, expect, it } from "vitest";
import type { ActivityTransaction } from "../../../../shared/live-ui/domain/snapshot";
import { landingTransactionRows } from "./landing-transaction-rows";

const row = (id: string, kind: ActivityTransaction["kind"], timestamp: number): ActivityTransaction => ({
  id, kind, outputTotalSompi: "1", accepted: true, timestampMs: String(timestamp),
});

describe("landing activity rows", () => {
  it("keeps the newest payments visible among mining rewards", () => {
    const live = [row("r1", "mining_reward", 90), row("p1", "transaction", 40), ...Array.from({ length: 6 }, (_, i) => row(`r${i + 2}`, "mining_reward", 89 - i))];
    const indexed = [row("p2", "pq_payment", 50), row("p1", "transaction", 40)];
    const rows = landingTransactionRows(live, indexed);
    expect(rows?.slice(0, 3).map(entry => entry.id)).toEqual(["p2", "p1", "r1"]);
    expect(rows?.length).toBe(7);
    expect(new Set(rows?.map(entry => entry.id)).size).toBe(rows?.length);
  });

  it("uses indexed rows when no live row exists and keeps a bounded list", () => {
    const indexed = Array.from({ length: 7 }, (_, i) => row(`p${i}`, "pq_payment", 10 + i));
    expect(landingTransactionRows(undefined, indexed)?.map(entry => entry.id)).toEqual(["p6", "p5", "p0", "p1", "p2", "p3", "p4"]);
    expect(landingTransactionRows(undefined, undefined)).toBeUndefined();
  });
});
