import { describe, expect, it } from "vitest";
import { LiveTransactions } from "../../../../shared/live-ui/domain/live-transactions";
import type { ActivityTransaction } from "../../../../shared/live-ui/domain/snapshot";

const id = "a".repeat(64);
const next = "b".repeat(64);
const event = (ids: string[]) => ({ dag: { timestampMs: "1700000000000" }, txs: ids.map(txId => ({ txId })) });
const indexed = (transactionId: string): ActivityTransaction => ({ id: transactionId, kind: "transaction", outputTotalSompi: "42", accepted: true, timestampMs: "1700000000000" });

describe("live transaction observations", () => {
  it("shows valid node IDs immediately without inventing acceptance or amounts, then reconciles with the index", () => {
    const feed = new LiveTransactions();
    feed.observe(event([id, "bad"]), 100);
    expect(feed.reconcile([], 101)).toEqual([{ id, kind: "unknown", outputTotalSompi: null, accepted: null, timestampMs: "1700000000000" }]);
    expect(feed.reconcile([indexed(id)], 102)).toEqual([indexed(id)]);
  });
  it("shows exact node amounts immediately without claiming acceptance", () => {
    const feed = new LiveTransactions();
    feed.observe({dag: {timestampMs: "1700000000000"}, txs: [{txId:id,kind:"mining_reward",outputTotalSompi:"9007199254741000"}]}, 0);
    expect(feed.reconcile([], 1)[0]).toEqual({id,kind:"mining_reward",outputTotalSompi:"9007199254741000",accepted:null,timestampMs:"1700000000000"});
  });
  it("retains only indexed rows in the indexed view across shorter samples", () => {
    const feed = new LiveTransactions();
    feed.observe(event([next]), 0);
    feed.reconcile([indexed(id)], 1);
    expect(feed.indexed()).toEqual([indexed(id)]);
    expect(feed.reconcile([], 2).find(row => row.id === id)).toEqual({...indexed(id), accepted:null});
    expect(feed.indexed()).toEqual([{...indexed(id), accepted:null}]);
    feed.reset();
    expect(feed.indexed()).toEqual([]);
  });
  it("retains the newest rows when timestamps tie or an older block arrives", () => {
    const feed = new LiveTransactions();
    const ids = Array.from({length: 9}, (_, i) => (i + 1).toString(16).padStart(64, "0"));
    feed.observe(event(ids.slice(0, 8)), 0);
    feed.observe(event([ids[8]!]), 1);
    feed.observe({dag:{timestampMs:"1"},txs:[{txId:"f".repeat(64)}]},2);
    expect(feed.reconcile([], 3).map(row => row.id)).toEqual([...ids].reverse().slice(0,8));
  });
  it("deduplicates events, retains provisional rows and clears on reset", () => {
    const feed = new LiveTransactions();
    feed.observe(event([id]), 0);
    feed.observe(event([id, next]), 1);
    expect(feed.reconcile([], 2).map(row => row.id)).toEqual([next, id]);
    expect(feed.reconcile([], 30002).map(row => row.id)).toEqual([next, id]);
    feed.observe(event([id]), 40000);
    feed.reset();
    expect(feed.reconcile([], 40001)).toEqual([]);
  });
});
