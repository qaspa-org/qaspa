// Synthetic metadata, no plugin code, authorization or artifact verification.
// Reproduce with the versions in ../QASPA_TS_WALLET_PLUGIN_COMPOSITION_2026-12-20.md.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { artifactPlannerPolicy, createArtifactPlanner, readReleaseManifest, type PlannerInput }
  from "@extension-foundation/artifact-planner";

const planner = await createArtifactPlanner(new Uint8Array(await readFile(
  new URL(import.meta.resolve("@extension-foundation/artifact-planner/solver.wasm")))));
const base = "demo/review", checks = "demo/accessibility", team = "demo/team";
const point = "review/checks", nested = "accessibility/rules";
const marker = "demo/review-checks-add-revision-one";
const ownerReleases = [
  { version: "1.0.0", revision: 1 },
  { version: "2.0.0", revision: 2 },
] as const;
const broad = ">=1.0.0 <3.0.0";

function solve(root: string | undefined, advertised: number[], requireMarker: boolean, dependency = broad) {
  const common = { publisher: "demo", target: "node", requires: [], host: [], peers: [], optional: [],
    provides: [], extensions: [], permissions: [] };
  const raw = [
    ...ownerReleases.map(owner => ({ ...common, id: base, version: owner.version,
      provides: owner.revision === 1 ? [{ id: marker, version: "1.0.0" }] : [] })),
    { ...common, id: checks, version: "1.0.0", requires: [{ id: base, range: dependency }],
      peers: requireMarker ? [{ id: marker, range: "1.0.0" }] : [],
      extensions: [{ point, revision: 1, operation: "add" }] },
    { ...common, id: team, version: "1.0.0", requires: [{ id: checks, range: "1.0.0" }],
      extensions: [{ point: nested, revision: 1, operation: "add" }] },
  ];
  const manifests: Record<string, string> = {};
  const releases = raw.map((entry, i) => {
    const digest = "sha256:" + String(i + 1).repeat(64);
    manifests[digest] = JSON.stringify(entry);
    return readReleaseManifest(manifests[digest], digest);
  });
  const roots = [{ id: team, range: "1.0.0" }];
  if (root !== undefined) roots.push({ id: base, range: root });
  const input: PlannerInput = {
    policy: artifactPlannerPolicy, snapshot: "demo/test", complete: true, window: "explicit-listed-releases",
    plugins: [base, checks, team], releases, manifests, scope: "demo/test", target: "node",
    hostRevision: "host/1", expectedRevision: "host/1", roots, bundles: [], capabilities: [],
    peerBindings: requireMarker ? { [marker]: [base] } : {},
    points: [{ id: nested, revision: 1, operations: ["add"] },
      ...advertised.map(revision => ({ id: point, revision, operations: ["add"] }))],
    denied: [], changes: { add: [base, checks, team], replace: [], remove: [] },
    limits: { bytes: 65536, candidates: 10, packages: 10, depth: 10, edges: 20, turns: 100, diagnostics: 16 },
  };
  const result = planner.plan(input);
  if (result.status === "refused") {
    assert.equal(result.reason, "unsatisfiable", JSON.stringify(result));
    return result.details.some(r => r.includes("unsupported-extension:" + point)) ? "point absent" :
      result.details.some(r => r.includes("missing-peer:" + marker)) ? "explicit peer absent" : "unsatisfiable";
  }
  assert.deepEqual(result.entries.map(e => e.id).sort(), [base, checks, team].sort());
  return result.entries.find(e => e.id === base)!.version;
}

// The Host deliberately supplies the union in several rows. Planning alone does not prove activation.
assert.equal(solve("1.0.0", [1], false), "1.0.0");
assert.equal(solve("2.0.0", [1, 2], false), "2.0.0");
assert.equal(solve("2.0.0", [2], false), "point absent");
assert.equal(solve("2.0.0", [1, 2], true), "unsatisfiable");
assert.equal(solve(broad, [1, 2], true), "1.0.0");
assert.equal(solve(undefined, [1, 2], true), "explicit peer absent");
// In these controls the publisher of B limits its artifact dependency independently of the Host.
assert.equal(solve(undefined, [1, 2], false, "1.x"), "1.0.0");
assert.equal(solve("2.0.0", [1, 2], false, "1.x"), "unsatisfiable");
console.log("Eight planner cases passed. Point presence alone did not establish release ownership.");
