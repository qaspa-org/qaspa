"use client";
import { useEffect, useState } from "react";
import type { DagSnapshot, DagSource } from "../domain/snapshot";
export type DagState = { snapshot: DagSnapshot | null; status: "loading" | "live" | "delayed" | "unavailable" };
export function useDag(source: DagSource): DagState {
  const [state, setState] = useState<DagState>({ snapshot: null, status: "loading" });
  useEffect(() => {
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let controller: AbortController | null = null;
    const stop = () => { clearTimeout(timer); controller?.abort(); controller = null; };
    const delayed = () => setState(s => ({ ...s, status: s.snapshot ? "delayed" : "unavailable" }));
    async function poll() {
      if (disposed || document.hidden || controller) return;
      const request = new AbortController();
      controller = request;
      const deadline = setTimeout(() => request.abort(), 8_000);
      try {
        const snapshot = await source(request.signal);
        if (!disposed && controller === request && !request.signal.aborted)
          setState({ snapshot, status: "live" });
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
