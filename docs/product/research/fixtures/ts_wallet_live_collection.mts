// Research only. Browser test with cooperative, preloaded implementations and one update.
// No remote artifact installation, React, GM graph mutation or production authority.
import { matchPointContributions, type OwnerExtensionPoint, type PointContributionFor } from "@extension-foundation/core";
import { createUpdateRuntime, type CandidateDescription, type PublicationReceipt } from "live-module-updates";

function check(ok: unknown, message: string): asserts ok {
  if (!ok) throw new Error(message);
}
const groups = ["summary", "extras"] as const;
type Group = typeof groups[number];
type Payload = { value: string; placement?: { group: string } };
const binding = { id: "test/card", revision: 1, operation: "add", validate(p: unknown): p is Payload {
  if (!p || typeof p !== "object" || !("value" in p) || typeof p.value !== "string" || !p.value) return false;
  if (!("placement" in p)) return Object.keys(p).length === 1;
  const hint = p.placement;
  return Object.keys(p).length === 2 && !!hint && typeof hint === "object" && Object.keys(hint).length === 1 &&
    "group" in hint && typeof hint.group === "string" && /^[a-z]{1,24}$/.test(hint.group);
} } as const;
const point = { id: "test/home", revision: 1, contracts: [binding] } as const satisfies OwnerExtensionPoint<Payload>;

// Example author-facing shape for this one binding. No global registry or computed plugin code.
function card(id: string, value: string, group?: Group): PointContributionFor<typeof point> {
  return { schemaVersion: 2, id, required: true, operation: binding.operation,
    extensionPoint: { id: point.id, revision: point.revision }, contract: { id: binding.id, revision: binding.revision },
    payload: group ? { value, placement: { group } } : { value } };
}
function authorCheck() {
  // @ts-expect-error outside this author's finite choice
  card("rate", "A", "first");
}
function admit(raw: unknown) {
  const result = matchPointContributions([raw], [point]);
  check(result.ok && result.selected.length === 1, "one matching declaration");
  const { id, payload } = result.selected[0];
  const hint = payload.placement?.group;
  const selected = groups.find(g => g === hint);
  return { id, title: payload.value, group: selected ?? "extras", unknown: !!hint && !selected };
}
const declA = card("rate", "A"), declB = card("rate", "B", "summary");
const fallback = admit({ ...declA, payload: { value: "old", placement: { group: "obsolete" } } });
check(fallback.group === "extras" && fallback.unknown, "well-formed unknown hint");
const invalid = matchPointContributions([{ ...declA, payload: { value: "bad", placement: { group: 1 } } }], [point]);
check(!invalid.ok && invalid.reason === "invalid-contribution-payload", "invalid hint");

const began = Promise.withResolvers<void>(), resume = Promise.withResolvers<void>();
const released: string[] = [], entered: string[] = [];
function candidate(generationId: string): CandidateDescription {
  return { generationId, closureId: "build/" + generationId, profile: "cooperative-operation-v1",
    contract: { id: "test/read", revision: "1" } };
}
function start(domainId: string, initial: string) {
  const basis = "test/config";
  let head = { generationId: initial, revision: "1" };
  let receipt: PublicationReceipt | undefined;
  const close = async (id: string) => {
    released.push(id);
    return { complete: true, settled: true, debts: [] };
  };
  const read = async (id: string) => {
    entered.push(id);
    if (id === "A1") { began.resolve(); await resume.promise; }
    return id;
  };
  const runtime = createUpdateRuntime<[], string>({
    domainId, limits: { maxAttempts: 2, maxCandidates: 2, maxRetainedPredecessors: 1, maxActiveWork: 4 },
    authority: {
      read: () => ({ domainId, basis, head }),
      publish: request => {
        if (receipt || request.domainId !== domainId || request.basis !== basis ||
          request.expectedHead.generationId !== head.generationId || request.expectedHead.revision !== head.revision) {
          return { status: "refused", request, reason: "stale" };
        }
        const previousHead = head;
        head = { generationId: request.candidate.generationId, revision: "2" };
        receipt = { status: "committed", request, previousHead, head };
        return receipt;
      },
      lookup: request => receipt && JSON.stringify(request) === JSON.stringify(receipt.request)
        ? { status: "known", receipt } : { status: "unknown" },
    },
    compatibility: { check: ({ candidate: next }) => next.contract.revision === "1" &&
      next.contract.id === "test/read" && next.generationId === "A2" && initial === "A1"
      ? { status: "compatible" } : { status: "refused", reason: "unsupported" } },
    initial: { candidate: candidate(initial), invoke: () => read(initial), release: () => close(initial) },
    preparation: { open: () => ({ prepare: () => ({ invoke: () => read("A2") }), close: () => close("A2") }) },
  });
  return { runtime, head: () => head.generationId };
}

type Live = ReturnType<typeof start>;
const cards = document.createElement("section"), draft = document.createElement("input");
document.body.append(draft, cards);
draft.value = "keep me";
draft.focus();
draft.setSelectionRange(1, 4);
function view(source: string, item: ReturnType<typeof admit>, live: Live) {
  const button = document.createElement("button"), generation = live.head();
  button.textContent = item.title;
  button.dataset.generation = generation;
  const current = () => mounted.get(source)?.button === button && generation === live.head();
  let pending: Promise<string> | undefined;
  async function dispatch() {
    if (!current()) return "stale";
    const reply = await live.runtime.invoke();
    check(reply.status === "returned" && reply.generationId === generation, "dispatch generation");
    if (current()) button.textContent = reply.value;
    return reply.value;
  }
  let clicks = 0;
  const listener = () => { clicks++; pending = dispatch(); };
  button.addEventListener("click", listener);
  return { source, group: item.group, button, dispatch, pending: () => pending, clicks: () => clicks,
    detach() { button.removeEventListener("click", listener); button.remove(); } };
}
// One contribution per source in this experiment. Keys here are assigned by the test Host.
type View = ReturnType<typeof view>;
const mounted = new Map<string, View>();
const trace: string[] = [];
function order(views: View[], pinned: readonly string[] = []) {
  const rank = (v: View) => pinned.includes(v.source) ? pinned.indexOf(v.source) : pinned.length;
  return views.sort((a, b) => groups.indexOf(a.group) - groups.indexOf(b.group) || rank(a) - rank(b) ||
    (a.source < b.source ? -1 : a.source > b.source ? 1 : 0));
}
function show(expected: string, source: string, next?: View) {
  mounted.get(source)?.detach();
  mounted.delete(source);
  if (next) mounted.set(source, next);
  const sorted = order([...mounted.values()]);
  check(order([...sorted].reverse()).every((v, i) => v === sorted[i]), "discovery order");
  sorted.forEach(({ button }, i) => {
    if (cards.children[i] !== button) cards.insertBefore(button, cards.children[i] ?? null);
  });
  const state = Array.from(cards.children, b => b.getAttribute("data-generation")).join("+");
  check(state === expected, "visible membership " + state);
  check(draft.value === "keep me" && draft === document.activeElement &&
    draft.selectionStart === 1 && draft.selectionEnd === 4, "draft, focus and selection");
  trace.push(state || "empty");
}
async function test() {
  show("", "a");
  const first = admit(declA), a = start("test/a", "A1"), old = view("a", first, a);
  show("A1", "a", old);
  old.button.click();
  await began.promise;
  const second = admit(declB), b = start("test/b", "B1"), other = view("b", second, b);
  show("B1+A1", "b", other);
  check(old.button.isConnected && first.id === second.id, "same local id, independent views");
  const sameGroup = { ...other, group: first.group };
  check(order([sameGroup, old])[0] === old && order([old, sameGroup], ["b"])[0] === sameGroup &&
    order([old, other], ["a"])[0] === other, "default order, user choice within group, fixed group order");
  const rejected = a.runtime.startUpdate({ attemptId: "reject", candidate: candidate("unsupported") });
  check(rejected.status === "started" && (await rejected.handle.completion).planning.status === "refused" &&
    old.button.isConnected && a.head() === "A1", "incompatible version leaves current view in place");
  const update = a.runtime.startUpdate({ attemptId: "update", candidate: candidate("A2") });
  check(update.status === "started" && (await update.handle.firstPublication).status === "committed", "publication");
  check(await old.dispatch() === "stale", "old handler between publication and render");
  const fresh = view("a", first, a);
  show("B1+A2", "a", fresh);
  old.button.click();
  check(old.clicks() === 1 && other.button === cards.firstChild && !released.length, "listener removal and sibling");
  fresh.button.click();
  other.button.click();
  check(await fresh.pending() === "A2" && await other.pending() === "B1", "useful new and sibling calls");
  resume.resolve();
  check(await old.pending() === "A1" && fresh.button.textContent === "A2" && old.button.textContent === "A", "late result");
  await update.handle.completion;
  check(released.join() === "A1", "held work released once");
  const closing = a.runtime.close();
  show("B1", "a");
  check((await closing).complete && await other.dispatch() === "B1", "remove A");
  const closingB = b.runtime.close();
  show("", "b");
  check((await closingB).complete, "last removal");
  const again = start("test/new-a", "A3"), replacement = view("a", first, again);
  show("A3", "a", replacement);
  check(await fresh.dispatch() === "stale" && await replacement.dispatch() === "A3", "reinstalled identity");
  show("", "a");
  check((await again.runtime.close()).complete && released.join() === "A1,A2,B1,A3" &&
    entered.join() === "A1,A2,B1,B1,A3", "exact calls and cleanup");
}
try {
  await test();
  document.body.textContent = "PASS " + trace.join(" / ");
} catch (error) {
  document.body.textContent = "FAIL " + String(error);
  throw error;
} finally {
  resume.resolve();
}
