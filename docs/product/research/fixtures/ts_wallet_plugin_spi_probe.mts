// Research only. Copy to a disposable directory before running.
// Versions and reproduction: ../QASPA_TS_WALLET_PLUGIN_SPI_REVIEW_2026-12-20.md
// Separate contract probes. No wallet, artifact execution, native renderer or durable authority.
import { readFile } from "node:fs/promises";
import { createArtifactPlanner, readReleaseManifest, artifactPlannerPolicy, type PlannerInput } from "@extension-foundation/artifact-planner";
import { matchContributions, matchPointContributions as match, contributionsForBinding, type OwnerExtensionPoint,
  type PointContributionFor } from "@extension-foundation/core";
import { compileComposition, defineModule, many, type CompositionProfile } from "@get-modular/core";
import { checkNamespaces } from "@get-modular/conformance";
import { createUpdateRuntime, type BoundInvocation, type CandidateDescription,
  type PublicationReceipt } from "live-module-updates";

function expect(ok: unknown, label: string): asserts ok {
  if (!ok) throw new Error(label);
}
type Card = { style: "small" | "wide" };
const point = { id: "home/widget", revision: 1, contracts: [{
  operation: "add", id: "home/card", revision: 1, validate(v: unknown): v is Card {
    return typeof v === "object" && v !== null && Object.keys(v).length === 1 &&
      "style" in v && (v.style === "small" || v.style === "wide");
  },
}] } as const satisfies OwnerExtensionPoint<Card>;
const entry = { schemaVersion: 2, id: "tile", required: true,
  extensionPoint: { id: point.id, revision: point.revision }, operation: "add",
  contract: { id: "home/card", revision: 1 }, payload: { style: "small" },
} as const satisfies PointContributionFor<typeof point>;
function authorChecks() {
  // @ts-expect-error wrong operation
  const wrong: PointContributionFor<typeof point> = { ...entry, operation: "observe" };
  // @ts-expect-error wrong schema
  const bad: PointContributionFor<typeof point> = { ...entry, payload: { style: "other" } };
  // @ts-expect-error unknown revision
  const newer: PointContributionFor<typeof point> = { ...entry, contract: { id: "home/card", revision: 2 } };
}
const second = { ...entry, payload: { style: "wide" } };
const a = match([entry], [point]), b = match([second], [point]);
expect(a.ok && b.ok, "independent");
const cards = contributionsForBinding(b.selected, point, point.contracts[0]);
expect(cards[0].payload.style === "wide" && Object.isFrozen(cards[0].payload), "projection");
function selectedChecks() {
  // @ts-expect-error admitted snapshot is readonly
  cards[0].payload.style = "small";
}
function refuses(input: unknown, reason: string, owners: readonly OwnerExtensionPoint<unknown>[] = [point]) {
  const r = match(input, owners);
  expect(!r.ok && r.reason === reason && !("selected" in r), reason);
}
refuses([entry, second], "duplicate-contribution-identity");
// Neither reader can infer a lossless conversion. The earlier input has no schemaVersion key.
const legacy = { id: entry.id, contract: entry.contract.id, revision: entry.contract.revision,
  required: entry.required, payload: entry.payload };
const binding = point.contracts[0];
const oldOwner = { id: binding.id, revision: binding.revision, validate: binding.validate };
expect(matchContributions([legacy], [oldOwner]).ok, "legacy untagged");
for (const wrong of [entry, { ...legacy, schemaVersion: 1 }]) {
  const result = matchContributions([wrong], [oldOwner]);
  expect(!result.ok && result.reason === "invalid-contribution-carrier", "legacy closed shape");
}
refuses([legacy], "invalid-contribution-carrier");
refuses([{ ...entry, schemaVersion: 1 }], "invalid-contribution-carrier");
const oldPair = [oldOwner, { ...oldOwner, revision: 2 }];
const repeated = matchContributions([legacy], oldPair);
expect(!repeated.ok && repeated.reason === "invalid-owner-contracts", "one revision per legacy owner");
const pair = { ...point, contracts: [binding, { ...binding, revision: 2 }] };
const both = match([entry, { ...entry, id: "other", contract: { ...entry.contract, revision: 2 } }], [pair]);
expect(both.ok && both.selected.length === 2, "two explicit bindings");
console.log("EF untagged and point readers are disjoint, exact revision checks passed");
refuses([{ ...entry, placement: { group: "extra" } }], "invalid-contribution-carrier");
refuses([{ ...entry, payload: { render() {} } }], "invalid-contribution-carrier");
refuses([{ ...entry, operation: "observe", required: false }], "unsupported-point-operation");
refuses([entry, { ...entry, id: "other", required: false, payload: { style: "unknown" } }], "invalid-contribution-payload");
refuses([{ ...entry, payload: { style: "small", optionalField: 1 } }], "invalid-contribution-payload");
const newer = { ...point, revision: 2 };
const optionalEntry = { ...entry, required: false, extensionPoint: { id: point.id, revision: 3 } };
const optional = match([optionalEntry], [point, newer]);
expect(optional.ok && optional.selected.length === 0 && optional.omitted[0].reason === "unsupported-point-revision", "exact match");
const required = match([{ ...optionalEntry, required: true }], [point, newer]);
expect(!required.ok && required.reason === "unsupported-required-point-revision", "no revision fallback");
const entries = Array.from({ length: 200 }, (_, i) => ({ ...entry, id: "tile/" + i }));
refuses(entries, "invalid-contribution-carrier");
refuses(entries.slice(0, 65), "invalid-contribution-carrier");
expect(match(entries.slice(0, 64), [point]).ok, "64");
const table = Array.from({ length: 65 }, (_, i) => ({ ...point, revision: i + 1 }));
refuses([entry], "invalid-owner-points", table);
refuses([entry], "invalid-owner-points", [{ ...point, contracts: table.map(p => ({ ...point.contracts[0], revision: p.revision })) }]);
const owners = Array.from({ length: 200 }, (_, i) => ({ ...point, id: "home/card/" + i }));
const start = performance.now();
for (let j = 0; j < 101; j++) {
  const admitted = owners.map(p => match([{ ...entry, extensionPoint: { id: p.id, revision: 1 } }], [p]));
  expect(admitted.every(d => d.ok && d.selected.length === 1), "200 separate candidates");
}
console.log("EF 200 x 1, mean ms (101 passes)", (performance.now() - start) / 101);

// A synthetic release, not a signature or artifact admission test.
const rawManifest = JSON.stringify({
  publisher: "demo", id: "demo/cards", version: "1.0.0", target: "node",
  requires: [], host: [], peers: [], optional: [], provides: [], permissions: [],
  extensions: [{ point: optionalEntry.extensionPoint.id, revision: optionalEntry.extensionPoint.revision,
    operation: optionalEntry.operation }],
});
const digest = "sha256:" + "a".repeat(64);
const planner = await createArtifactPlanner(new Uint8Array(await readFile(
  new URL(import.meta.resolve("@extension-foundation/artifact-planner/solver.wasm")))));
function resolveWith(revision: number) {
  const input: PlannerInput = {
    policy: artifactPlannerPolicy, snapshot: "demo/test", complete: true, window: "explicit-listed-releases",
    plugins: ["demo/cards"], releases: [readReleaseManifest(rawManifest, digest)], manifests: { [digest]: rawManifest },
    scope: "demo/test", target: "node", hostRevision: "host/1", expectedRevision: "host/1",
    roots: [{ id: "demo/cards", range: "1.0.0" }], bundles: [], capabilities: [], peerBindings: {},
    points: [1, revision].map(r => ({ id: point.id, revision: r, operations: ["add"] })), denied: [],
    changes: { add: ["demo/cards"], replace: [], remove: [] },
    limits: { bytes: 65536, candidates: 2, packages: 2, depth: 2, edges: 2, turns: 100, diagnostics: 16 },
  };
  return planner.plan(input);
}
const mismatch = resolveWith(2);
expect(mismatch.status === "refused" && mismatch.reason === "unsatisfiable" &&
  mismatch.details.includes("demo/cards@1.0.0:unsupported-extension:home/widget"), JSON.stringify(mismatch));
expect(resolveWith(3).status === "planned", "release with matching extension");
console.log("EF planner refused missing extension, core omitted optional revision", mismatch.details[0]);

// GM orders provider implementations. The same provider cannot occupy two entries in one row.
const capability = { capabilityId: "demo/widget", compatibility: { family: "exact",
  familyVersion: 1, token: "demo/widget/v1" } } as const;
const ids = ["demo/app", "demo/app/plugin", "demo/home"];
const declarations = ids.map(id => defineModule({ kind: "get-modular.module-declaration", schemaVersion: 1,
  moduleId: id, implementationId: id, owner: { authority: "demo", path: id.split("/").slice(1) },
  provides: id === ids[2] ? [] : [capability], slots: id !== ids[2] ? [] :
    [{ ...capability, slotId: "tiles", cardinality: many({ min: 0, max: 3 }) }] }));
checkNamespaces({ namespace: "demo", declarations });
async function plan(order: number[], reverse = false) {
  const profile: CompositionProfile = { kind: "get-modular.composition-profile", schemaVersion: 1,
    profileId: "demo/default", roots: [ids[2]], selections: ids.map(id => ({ moduleId: id, implementationId: id })),
    bindings: [{ consumerImplementationId: ids[2], slotId: "tiles", providerImplementationIds: order.map(i => ids[i]) }] };
  return compileComposition({ declarations: reverse ? [...declarations].reverse() : declarations, profile });
}
const ba = await plan([1,0]), shuffled = await plan([1,0], true), ab = await plan([0,1]), twice = await plan([0,1,0]);
expect(ba.ok && shuffled.ok && ab.ok, JSON.stringify(ba));
expect(ba.plan.bindings[0].providerImplementationIds.join() === "demo/app/plugin,demo/app", "row");
expect(ba.digest === shuffled.digest && ba.digest !== ab.digest, "digest");
expect(!twice.ok && twice.diagnostics.some(d => d.code === "binding.duplicate"), "duplicate provider");
console.log("GM nested IDs, profile order, digest and duplicate checks passed");

// LMU accounts for finite calls, including descendants. Use deterministic barriers, not timers.
const domainId = "test/widget", basis = "layout/1";
const candidate = (generationId: string): CandidateDescription => ({ generationId, closureId: "build/" + generationId,
  contract: { id: "test/cards", revision: "1" }, profile: "cooperative-operation-v1" });
let head = { generationId: "A", revision: "1" };
let receipt: PublicationReceipt | undefined;
type Args = readonly ["hold" | "read"];
let saved: BoundInvocation<Args, string> | undefined;
const held = Promise.withResolvers<void>(), resume = Promise.withResolvers<void>();
const released: string[] = [];
const release = async (name: string) => {
  released.push(name);
  return { complete: true, settled: true, debts: [] };
};
// A single in-memory publication for this experiment.
const runtime = createUpdateRuntime<Args, string>({
  domainId, limits: { maxAttempts: 3, maxCandidates: 3, maxRetainedPredecessors: 1, maxActiveWork: 8 },
  authority: {
    read: () => ({ domainId, head, basis }),
    publish: request => {
      if (receipt || request.domainId !== domainId || request.basis !== basis ||
          request.expectedHead.revision !== head.revision || request.expectedHead.generationId !== head.generationId) {
        return { status: "refused", request, reason: "stale" };
      }
      const previousHead = head;
      head = { generationId: request.candidate.generationId, revision: "2" };
      receipt = { status: "committed", request, head, previousHead };
      return receipt;
    },
    lookup: request => receipt && JSON.stringify(request) === JSON.stringify(receipt.request)
      ? { status: "known", receipt } : { status: "unknown" },
  },
  compatibility: { check: ({ candidate: c }) => c.contract.revision === "1" && c.generationId === "B"
    ? { status: "compatible" } : { status: "refused", reason: "unsupported" } },
  initial: { candidate: candidate("A"), release: () => release("A"), async invoke(context, command) {
    if (command === "hold") {
      saved = context;
      held.resolve();
      await resume.promise;
      const child = await context.invoke("read");
      expect(child.status === "returned" && child.value === "A", "nested A");
    }
    return "A";
  } },
  preparation: { open: () => ({ prepare: () => ({ invoke: () => "B" }), close: () => release("B") }) },
});
try {
  const refused = runtime.startUpdate({ attemptId: "bad", candidate: { ...candidate("C"), contract: { id: "test/cards", revision: "9" } } });
  expect(refused.status === "started" && (await refused.handle.completion).planning.status === "refused", "incompatible");
  const old = runtime.invoke("hold");
  await held.promise;
  const update = runtime.startUpdate({ attemptId: "ok", candidate: candidate("B") });
  expect(update.status === "started" && (await update.handle.firstPublication).status === "committed", "publish");
  const fresh = await runtime.invoke("read");
  expect(fresh.status === "returned" && fresh.value === "B" && released.length === 0, "B during A");
  resume.resolve();
  const was = await old;
  expect(was.status === "returned" && was.value === "A" && saved, "A still valid");
  const stale = await saved.invoke("read");
  expect(stale.status === "refused" && stale.reason === "continuation-closed", "escape");
  await update.handle.completion;
  expect(released.join() === "A", "release order");
} finally {
  resume.resolve();
  expect((await runtime.close()).complete && released.join() === "A,B", "cleanup");
}
console.log("LMU refusal, held A + nested A, new B, closed continuation, cleanup passed");
