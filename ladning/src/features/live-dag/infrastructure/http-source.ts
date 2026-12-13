import { DAG_MAX_AGE_MS, parseDagSnapshot, type DagSource } from "../domain/snapshot";
export const fetchDagSnapshot: DagSource = async (signal) => {
  const response = await fetch("/api/landing-dag", { signal, cache: "no-store", headers: { Accept: "application/json" } });
  if (!response.ok) throw new Error("DAG source unavailable");
  const body = await response.text();
  if (body.length > 512_000) throw new Error("DAG response too large");
  const snapshot = parseDagSnapshot(JSON.parse(body));
  const age = Date.now() - Date.parse(snapshot.observedAt);
  if (age > DAG_MAX_AGE_MS || age < -30_000) throw new Error("DAG source timestamp not current");
  return snapshot;
};
