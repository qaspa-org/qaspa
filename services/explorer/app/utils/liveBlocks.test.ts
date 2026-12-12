import { createBlockDeduper, mergeLiveBlock, type LiveBlock } from "./liveBlocks";
import { describe, expect, it } from "vitest";

const b = (hash: string, blueScore: number): LiveBlock => ({ block_hash: hash, blueScore: String(blueScore) });

describe("live block events", () => {
  it("counts and lists a duplicate event once and orders out-of-order events by blue score", () => {
    const dedupe = createBlockDeduper();
    let blocks: LiveBlock[] = [];
    let count = 0;
    const events = [b("b2", 2), b("b3", 3), b("b2", 2), b("b1", 1), b("b3", 3), b("b4", 4)];
    for (const e of events) {
      if (!dedupe.accept(e.block_hash)) continue;
      count++;
      blocks = mergeLiveBlock(blocks, e, 20);
    }
    expect(count).toBe(4);
    expect(blocks.map((x) => x.block_hash)).toEqual(["b4", "b3", "b2", "b1"]);
  });

  it("keeps the newest blocks within the bound and ignores a listed hash", () => {
    let blocks: LiveBlock[] = [];
    for (let i = 1; i <= 25; i++) blocks = mergeLiveBlock(blocks, b(`b${i}`, i), 20);
    expect(blocks).toHaveLength(20);
    expect(blocks[0].block_hash).toBe("b25");
    expect(blocks[19].block_hash).toBe("b6");
    expect(mergeLiveBlock(blocks, b("b25", 25), 20)).toBe(blocks);
    expect(mergeLiveBlock(blocks, b("late", 1), 20)).toEqual(blocks); // older than the window: not shown
  });

  it("forgets only beyond its limit", () => {
    const dedupe = createBlockDeduper(2);
    expect([dedupe.accept("a"), dedupe.accept("b"), dedupe.accept("a")]).toEqual([true, true, false]);
    dedupe.accept("c"); // evicts "a"
    expect([dedupe.accept("b"), dedupe.accept("a")]).toEqual([false, true]);
  });
});
