import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { fetchDagSnapshot } from "./http-source";
import { parseDagSnapshot } from "../domain/snapshot";

const hash = "a".repeat(64);
const now = new Date().toISOString();
const snapshot = {
  network: "qaspa-devnet", genesis: hash, indexedBlocks: "1",
  observedAt: now, countObservedAt: now,
  blocks: [{hash, daaScore:"0", timestampMs:"0", parents:[]}],
};
let mode = "good";
const server = createServer((_req, res) => {
  if (mode === "unavailable") { res.writeHead(503, {"content-type":"application/json"}).end("{}"); return; }
  if (mode === "html") { res.writeHead(200, {"content-type":"text/html"}).end("<html>not data</html>"); return; }
  if (mode === "redirect") { res.writeHead(302, {location:"/other"}).end(); return; }
  res.writeHead(200, {"content-type":"application/json"});
  if (mode === "oversize") { res.end(" ".repeat(520_000)); return; }
  if (mode === "invalid") { res.end("{"); return; }
  if (mode === "abort") {
    res.write("{");
    const timer = setTimeout(() => res.end("}"), 10_000);
    res.on("close", () => clearTimeout(timer));
    return;
  }
  res.end(JSON.stringify(snapshot));
});
beforeAll(async () => {
  await new Promise<void>((resolve,reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  const url = "http://127.0.0.1:" + (server.address() as AddressInfo).port;
  const nativeFetch = globalThis.fetch;
  vi.stubGlobal("fetch", (input: string, init: RequestInit) => nativeFetch(new URL(input,url),init));
});
afterAll(async () => {
  vi.unstubAllGlobals();
  server.closeAllConnections();
  await new Promise<void>(resolve => server.close(() => resolve()));
});
describe("DAG HTTP adapter over actual loopback HTTP", () => {
  it("keeps the time of the supply apart from the time of the hashrate", async () => {
    const at = (seconds: number) => new Date(Date.parse(now) - seconds * 1000).toISOString();
    const parse = (metrics: object) => parseDagSnapshot({...snapshot, ...metrics});
    expect(parse({hashrateHps:"5", indexedSupplySompi:"7", metricsObservedAt:at(1), supplyObservedAt:at(9)}))
      .toMatchObject({metricsObservedAt:at(1), supplyObservedAt:at(9)});
    // An API from before this field has one time for both
    expect(parse({indexedSupplySompi:"7", metricsObservedAt:at(1)}).supplyObservedAt).toBe(at(1));
    expect(parse({hashrateHps:"5", metricsObservedAt:at(1)}).supplyObservedAt).toBeUndefined();
    expect(() => parse({indexedSupplySompi:"7", metricsObservedAt:at(1), supplyObservedAt:at(-60)})).toThrow();
  });
  it("accepts valid data, rejects all unsupported responses, and recovers", async () => {
    mode = "good";
    expect(await fetchDagSnapshot(new AbortController().signal)).toEqual(snapshot);
    for (const value of ["unavailable","html","redirect","oversize","invalid"]) {
      mode = value;
      await expect(fetchDagSnapshot(new AbortController().signal)).rejects.toThrow();
    }
    mode = "abort";
    await expect(fetchDagSnapshot(AbortSignal.timeout(100))).rejects.toThrow();
    mode = "good";
    expect(await fetchDagSnapshot(new AbortController().signal)).toEqual(snapshot);
  });
});
