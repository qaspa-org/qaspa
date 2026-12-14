import { parseDagSnapshot, type DagSource } from "../domain/snapshot";

const MAX_BYTES = 512_000;
export const createDagSource = (url: string): DagSource => async (signal) => {
  const response = await fetch(url, {
    signal, cache: "no-store", redirect: "error", headers: { Accept: "application/json" },
  });
  if (!response.ok || !response.body || !response.headers.get("content-type")?.toLowerCase().includes("application/json")) {
    await response.body?.cancel().catch(()=>undefined);
    throw new Error("DAG source unavailable");
  }
  // Bound bytes while reading, not after allocating an unbounded response.
  const reader = response.body.getReader();
  const decoder = new TextDecoder("utf-8", { fatal: true });
  let size = 0, body = "";
  try {
    for (;;) {
      const {done, value} = await reader.read();
      if (done) break;
      size += value.byteLength;
      if (size > MAX_BYTES) throw new Error("DAG response too large");
      body += decoder.decode(value, {stream:true});
    }
    body += decoder.decode();
  } finally {
    // cancel on invalid or oversized data, then release the reader in every path.
    try { await reader.cancel(); } finally { reader.releaseLock(); }
  }
  return parseDagSnapshot(JSON.parse(body));
};

export const fetchDagSnapshot = createDagSource("/api/landing-dag");
