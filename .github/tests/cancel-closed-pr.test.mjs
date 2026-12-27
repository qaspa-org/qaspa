// Run with node --test .github/tests/cancel-closed-pr.test.mjs. No API calls.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const workflow = readFileSync(new URL("../workflows/cancel-closed-pr.yml", import.meta.url), "utf8");
const script = workflow.split("script: |\n")[1];
const AsyncFunction = Object.getPrototypeOf(async () => {}).constructor;
const cleanup = new AsyncFunction("github", "context", "core", script);
const pr = { number: 339, state: "closed", closed_at: "2026-12-27T13:20:14Z", head: { ref: "feat/site", sha: "abc" } };
const run = {
  head_branch: pr.head.ref, head_sha: pr.head.sha, head_repository: { full_name: "owner/repo" },
  event: "pull_request", status: "queued", created_at: "2026-12-27T12:46:18Z", pull_requests: [{ number: pr.number }],
};

async function simulate(overrides, { open = [], live = pr, conflict = false } = {}) {
  const cancelled = [];
  const github = {
    paginate: async (_, query) => {
      assert.equal(query.event, "pull_request");
      assert.equal(query.head_sha, pr.head.sha);
      assert.equal(query.branch, pr.head.ref);
      return overrides.map((item, index) => ({ ...run, id: index + 1, ...item }));
    },
    rest: {
      pulls: { get: async () => ({ data: live }), list: async () => ({ data: open }) },
      actions: { cancelWorkflowRun: async ({ run_id }) => {
        if (conflict && run_id === 1) throw Object.assign(new Error("completed"), { status: 409 });
        cancelled.push(run_id);
      } },
    },
  };
  await cleanup(github, { repo: { owner: "owner", repo: "repo" }, payload: { pull_request: pr }, runId: 99 }, { info() {} });
  return cancelled;
}

test("only active checks for this PR and commit before close", async () => {
  assert.deepEqual(await simulate([
    {}, { status: "in_progress" }, { status: "completed" }, { event: "push" }, { event: "workflow_dispatch" },
    { head_branch: "master" }, { head_sha: "other" }, { head_repository: { full_name: "fork/repo" } },
    { pull_requests: [{ number: 338 }] }, { created_at: pr.closed_at }, { id: 99 }, { pull_requests: null },
  ]), [1, 2]);
});

test("missing association after merge requires an unshared branch", async () => {
  assert.deepEqual(await simulate([{ pull_requests: [] }]), [1]);
  assert.deepEqual(await simulate([{ pull_requests: [] }], { open: [{ number: 340 }] }), []);
});

test("reopen or a newer close supersedes this event", async () => {
  for (const change of [{ state: "open" }, { closed_at: "2026-12-27T14:00:00Z" }, { head: { sha: "new" } }]) {
    assert.deepEqual(await simulate([{}], { live: { ...pr, ...change } }), []);
  }
});

test("a completion race does not prevent remaining cancellations", async () => {
  assert.deepEqual(await simulate([{}, {}], { conflict: true }), [2]);
});
