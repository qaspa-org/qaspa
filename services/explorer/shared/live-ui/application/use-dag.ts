"use client";
import { useEffect, useState } from "react";
import { snapshotLifetime, type DagSnapshot, type DagSource } from "../domain/snapshot";
type SupplySample = { genesis: string; sompi: string; observedAt: string };
export type DagState = { snapshot: DagSnapshot | null; status: "loading" | "live" | "delayed" | "unavailable"; lastSupply?: SupplySample };

// Keep the verified sample separate from the current API snapshot. A missing
// optional field is not zero and is never silently advertised as live.
function acceptSnapshot(previous: DagState, snapshot: DagSnapshot): DagState {
  const lastSupply = snapshot.indexedSupplySompi !== undefined && snapshot.metricsObservedAt
    ? { genesis: snapshot.genesis, sompi: snapshot.indexedSupplySompi, observedAt: snapshot.metricsObservedAt }
    : previous.lastSupply?.genesis === snapshot.genesis ? previous.lastSupply : undefined;
  return { snapshot, status: "live", ...(lastSupply ? { lastSupply } : {}) };
}
export function useDag(source: DagSource): DagState {
  const [state, setState] = useState<DagState>({ snapshot: null, status: "loading" });
  useEffect(() => {
    setState({snapshot:null,status:"loading"});
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let expiry: ReturnType<typeof setTimeout> | undefined;
    let controller: AbortController | null = null;
    const stop = () => {
      clearTimeout(timer);
      clearTimeout(expiry);
      controller?.abort();
      controller = null;
    };
    const delayed = () => setState(s => ({ ...s, status: s.snapshot ? "delayed" : "unavailable" }));
    async function poll() {
      if (disposed || document.hidden || controller) return;
      const request = new AbortController();
      controller = request;
      const deadline = setTimeout(() => request.abort(), 8_000);
      try {
        const snapshot = await source(request.signal);
        if (!disposed && controller === request && !request.signal.aborted && !document.hidden) {
          const lifetime = snapshotLifetime(snapshot, Date.now());
          if (!lifetime) throw new Error("Expired DAG observation");
          clearTimeout(expiry);
          setState(previous => acceptSnapshot(previous, snapshot));
          expiry = setTimeout(delayed, lifetime);
        } else if (!disposed && controller === request && !document.hidden) delayed();
      } catch {
        if (!disposed && controller === request && !document.hidden) delayed();
      } finally {
        clearTimeout(deadline);
        if (controller === request) {
          controller = null;
          if (!disposed && !document.hidden) timer = setTimeout(poll, 3_000);
        }
      }
    }
    function visibility() {
      stop();
      if (document.hidden) setState(s => ({ ...s, status: s.snapshot ? "delayed" : "loading" }));
      else void poll();
    }
    document.addEventListener("visibilitychange", visibility);
    void poll();
    return () => { disposed = true; stop(); document.removeEventListener("visibilitychange", visibility); };
  }, [source]);
  return state;
}
