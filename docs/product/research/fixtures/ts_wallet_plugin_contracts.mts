// Research/type probe. Only the imports are released APIs. No installer or permission engine.
// Reproduction and proposed owners: ../QASPA_TS_WALLET_PLUGIN_ACCEPTANCE_2026-12-20.md
import assert from "node:assert/strict";
import { matchPointContributions, contributionsForBinding,
  type ContractReference, type ContributionOperation, type OwnerExtensionPoint,
  type PointContributionFor } from "@extension-foundation/core";
import type { LockEntry, Release, PlannerInput, PriorLock, PlanResult } from "@extension-foundation/artifact-planner";
import type { PublicationState, UpdateSnapshot } from "live-module-updates";

// CORE / author: the independently published feature contract fixes the coordinates.
type Label = Readonly<{ label: string; message: string }>;
type AddInput = Readonly<{
  id: string; value: Label; required?: boolean;
  schemaVersion?: never; extensionPoint?: never; operation?: never; contract?: never;
  payload?: never; owner?: never;
}>;
const binding = {
  id: "review/title-rule", revision: 1, operation: "add",
  validate(this: void, v: unknown): v is Label {
    return typeof v === "object" && v !== null && Object.keys(v).length === 2 &&
      "label" in v && typeof v.label === "string" && "message" in v && typeof v.message === "string";
  },
} as const;
const point = { id: "titles/checks", revision: 1, contracts: [binding] } as const satisfies OwnerExtensionPoint<Label>;
type Envelope = PointContributionFor<typeof point>;
type TitleRules = { readonly checks: { readonly add: (input: AddInput) => Envelope } };
type Evaluate = (title: string) => "pass" | "finding";
const label = { label: "Component", message: "Add a component name" } as const;
const input = { id: "component", value: label } as const satisfies AddInput;

// PLAN / proposal. Same binding for a host or an explicitly owned plugin point.
type Provider = Readonly<{ kind: "host" }> |
  Readonly<{ kind: "plugin"; publisher: string; pluginId: string }>;
type Binding = Readonly<{
  point: ContractReference; operation: ContributionOperation; contract: ContractReference;
}>;
type Demand = Binding & Readonly<{ contributionId: string; owner: Provider; required: boolean }>;
type ProposedRelease = Omit<Release, "extensions"> & Readonly<{
  offers: readonly Binding[]; extensions: readonly Demand[];
}>;
type Selection = Readonly<{
  consumer: LockEntry; contributionId: string; binding: Binding;
  provider: Readonly<{ kind: "host"; revision: string }> |
    Readonly<{ kind: "plugin"; release: LockEntry }>;
}>;

type Omission = Readonly<{
  consumer: LockEntry; contributionId: string;
  reason: "owner-absent" | "point-absent" | "binding-absent";
}>;
type Bindings = Readonly<{ selections: readonly Selection[]; omissions: readonly Omission[] }>;
// The existing hostRevision covers the complete verified hostOffers snapshot.
type ProposedInput = Omit<PlannerInput, "releases" | "points" | "prior"> & Readonly<{
  releases: readonly ProposedRelease[]; hostOffers: readonly Binding[];
  prior?: PriorLock & Bindings;
}>;
type ProposedPlan = Extract<PlanResult, { status: "refused" }> |
  (Extract<PlanResult, { status: "planned" }> & Bindings);

// HOST private facts. A command never accepts identity, "allowed" or raw grants from the caller.
type Basis = Readonly<{
  scopeId: string; actorId: string; installationId: string; installationRevision: string;
  head: Readonly<{ generationId: string; revision: string }> | null;
  policyRevision: string; grantRevision: string; configRevision: string;
  candidateDigest: string; planDigest: string; profileId: string;
}>;
type Preview = Readonly<{ status: "ready"; previewId: string; basis: Basis }> |
  Readonly<{ status: "blocked"; reason: "incomplete" | "incompatible" | "unsupported" | "denied" }>;
type Apply = Readonly<{ previewId: string; attemptId: string; consentId: string }>;
type ApplyOutcome =
  | Readonly<{ status: "accepted"; attemptId: string }>
  | Readonly<{ status: "refused"; reason: "stale" | "denied" | "attempt-mismatch" | "busy" }>
  | Readonly<{ status: "unknown"; attemptId: string }>;
type Click = Readonly<{
  contributionRef: string; expectedGenerationId: string; documentId: string;
  documentRevision: string; requestId: string;
}>;
type EvaluateResult = Readonly<{ status: "ok"; outcome: ReturnType<Evaluate> }> |
  Readonly<{ status: "unavailable"; reason: "denied" | "stale" | "timeout" | "invalid-output" }>;

// KIT read-only port. No raw LMU causes, receipts or customer input cross this boundary.
type Observation = Readonly<{
  publication: PublicationState["status"]; adoption: UpdateSnapshot["adoption"]["status"];
  currentGeneration: string | null; outstanding: number | null;
  cleanup: "unknown" | "pending" | "debt" | "released";
  freshness: "current" | "stale";
}> | Readonly<{ freshness: "incomplete" | "unavailable" }>;
type Inspection = { readonly inspect: (attemptId: string) => Promise<Observation> };

// Compile only. Each marked line must fail separately. No declared proposed API runs.
function typeChecks(rules: TitleRules, inspect: Inspection, preview: Preview, offer: Binding,
    release: LockEntry, apply: Apply, click: Click, result: EvaluateResult, planner: ProposedInput) {
  const selectedHost: Selection["provider"] = { kind: "host", revision: planner.hostRevision };
  const good: Envelope = rules.checks.add(input);
  rules.checks.add({ ...input, required: false });
  // @ts-expect-error operation comes from the binding
  rules.checks.add({ ...input, operation: "replace" });
  // @ts-expect-error no caller-supplied format
  rules.checks.add({ ...input, schemaVersion: 2 });
  // @ts-expect-error no caller-supplied point
  rules.checks.add({ ...input, extensionPoint: point });
  // @ts-expect-error the title-rule profile has no capacity payload
  rules.checks.add({ ...input, value: { capacity: 7 } });
  // @ts-expect-error the exact contract revision cannot be changed
  const wrong: Envelope = { ...good, contract: { id: "review/title-rule", revision: 2 } };
  // @ts-expect-error plugin ownership needs the publisher
  const ambiguous: Demand = { ...offer, contributionId: input.id, owner: { kind: "plugin", pluginId: "demo/titles" }, required: true };
  // @ts-expect-error a verified plan binds the exact release, not an arbitrary ID
  const loose: Selection["provider"] = { kind: "plugin", release: release.id };
  // @ts-expect-error the caller cannot grant itself access
  const bypass: Apply = { ...apply, allowed: true };
  // @ts-expect-error the document owner supplies the value
  const raw: Click = { ...click, title: "unverified" };
  // @ts-expect-error the inspection adapter has no command port
  inspect.apply(apply);
  // @ts-expect-error a blocked preview has no ID to apply
  if (preview.status === "blocked") void preview.previewId;
  // @ts-expect-error a failed run has no successful outcome
  if (result.status === "unavailable") void result.outcome;
  // @ts-expect-error a guest cannot return free-form text
  const unexpected: Evaluate = () => "arbitrary";
  // @ts-expect-error a selected host binding must have a verified host revision
  const noRevision: Selection["provider"] = { kind: "host" };
}

// Fixed independent vectors against published Core. These do not simulate the future planner.
const expected = { schemaVersion: 2, id: "component", required: true,
  extensionPoint: { id: "titles/checks", revision: 1 }, operation: "add",
  contract: { id: "review/title-rule", revision: 1 }, payload: label } as const satisfies Envelope;
const accept = matchPointContributions([expected], [point]);
assert.equal(accept.ok, true);
if (accept.ok) assert.deepEqual(contributionsForBinding(accept.selected, point, binding), [expected]);
const missing = { ...expected, extensionPoint: { id: "titles/checks", revision: 2 } };
const optional = { ...expected, required: false };
const omitted = matchPointContributions([{ ...missing, required: false }], [point]);
assert.equal(omitted.ok, true);
if (omitted.ok) {
  assert.equal(omitted.selected.length, 0);
  assert.deepEqual(omitted.omitted.map(o => o.reason), ["unsupported-point-revision"]);
}
const refusals = [
  [[missing], "unsupported-required-point-revision"],
  [[{ ...optional, operation: "replace" }], "unsupported-point-operation"],
  [[{ ...optional, payload: { label: "incomplete" } }], "invalid-contribution-payload"],
  [[expected, expected], "duplicate-contribution-identity"],
  [[{ ...expected, owner: "untrusted" }], "invalid-contribution-carrier"],
] as const;
for (const [rows, reason] of refusals) {
  const checked = matchPointContributions(rows, [point]);
  assert.equal(checked.ok, false, reason);
  if (!checked.ok) assert.equal(checked.reason, reason);
}
console.log("Published Core: one accepted, one omitted and five exact refusal cases passed.");
