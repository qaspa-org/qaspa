"use client";
import { useEffect, useState } from "react";
import { snapshotLifetime, type DagSnapshot, type DagSource } from "../domain/snapshot";
export type DagState = { snapshot: DagSnapshot | null; status: "loading" | "live" | "delayed" | "unavailable" };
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
          setState({ snapshot, status: "live" });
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
