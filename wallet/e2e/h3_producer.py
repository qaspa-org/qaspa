#!/usr/bin/env python3
"""Decide which exact-head Mining Network Baseline run (H3 producer) Wallet H4 may consume, waiting within a budget.

    h3_producer.py --repo OWNER/REPO (--fixed-head SHA | --pr N) --deadline-epoch T [--interval S] [--status-file F]

The producer state is decided only from the run's own status and conclusion as reported by the Actions API, never
from the exit code of a watcher:

  completed + success for the exact head  -> exit 0, prints the run id on stdout (only whole-run success qualifies;
                                             h4_from_artifact.sh then rechecks provenance and the artifact manifest)
  no successful and no active run         -> exit 10 (caller rehearses the stand-in and reports NOT_RUN)
  still queued/in progress at deadline    -> exit 11, "producer still running": a later rerun of this job can consume it
  completed + failure/cancelled/...       -> exit 12, the producer really failed (only if no other exact-head run is
                                             active, e.g. a manual re-dispatch, which is then followed instead)
  required head changed during the wait   -> exit 13
  GitHub API unavailable after retries    -> exit 14

Runs whose head_sha differs from the required head are ignored even if the API returns them. For every non-zero exit
except 10 this script writes the H4 status line to --status-file and stderr; logs go to stderr only.
"""
import argparse
import json
import subprocess
import sys
import time

PRODUCER = "Mining Network Baseline"
FOUND, NONE, STILL_RUNNING, TERMINAL, HEAD_CHANGED, API_ERROR = 0, 10, 11, 12, 13, 14


class ApiError(Exception):
    pass


def log(msg):
    print(msg, file=sys.stderr, flush=True)


def gh(*args, attempts=3, pause=10.0):
    last = ""
    for attempt in range(attempts):
        proc = subprocess.run(["gh", *args], capture_output=True, text=True)
        if proc.returncode == 0:
            return proc.stdout
        last = (proc.stderr or proc.stdout).strip()
        log(f"gh {' '.join(args)} failed (attempt {attempt + 1}/{attempts}): {last}")
        if attempt + 1 < attempts:
            time.sleep(pause)
    raise ApiError(last or "gh failed")


class Producer:
    def __init__(self, repo, fixed_head=None, pr=None, retry_pause=10.0):
        self.repo, self.fixed_head, self.pr, self.retry_pause = repo, fixed_head, pr, retry_pause

    def required_head(self):
        if self.fixed_head:
            return self.fixed_head
        out = gh("pr", "view", str(self.pr), "-R", self.repo, "--json", "headRefOid", "-q", ".headRefOid",
                 pause=self.retry_pause)
        return out.strip()

    def runs(self, head):
        out = gh("api", "--method", "GET", f"repos/{self.repo}/actions/runs", "-f", f"head_sha={head}",
                 "-f", "per_page=100", pause=self.retry_pause)
        runs = json.loads(out).get("workflow_runs", [])
        return [r for r in runs if r.get("name") == PRODUCER and r.get("head_sha") == head]


def decide(producer, deadline, interval, now=time.time, sleep=time.sleep):
    """Return (exit code, run id or None, status line or None)."""
    head = producer.required_head()
    started = now()
    tracked = None
    while True:
        current = producer.required_head()
        if current != head:
            return HEAD_CHANGED, None, f"H4=NOT_RUN (required Mining head changed during H3 wait: {head} -> {current})"
        runs = producer.runs(head)
        success = [r for r in runs if r.get("status") == "completed" and r.get("conclusion") == "success"]
        if success:
            return FOUND, success[0]["id"], None
        active = [r for r in runs if r.get("status") != "completed"]
        if active:
            if tracked is None or tracked["id"] != active[0]["id"]:
                log(f"Following exact-head Mining run {active[0]['id']} ({head}), status {active[0].get('status')}")
            tracked = active[0]
        elif tracked is None:
            return NONE, None, None
        else:
            done = next((r for r in runs if r["id"] == tracked["id"]), tracked)
            return TERMINAL, done["id"], (
                f"H4=NOT_RUN (Mining run {done['id']} completed with conclusion "
                f"{done.get('conclusion') or 'unknown'}, no exact-head success for {head})")
        if now() >= deadline:
            waited = int((now() - started) // 60)
            return STILL_RUNNING, tracked["id"], (
                f"H4=NOT_RUN (producer still running after {waited}m wait budget; run {tracked['id']} "
                f"status {tracked.get('status')}; exact head {head}; rerun this job once that run has completed)")
        sleep(max(0.0, min(interval, deadline - now())))


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--repo", required=True)
    who = p.add_mutually_exclusive_group(required=True)
    who.add_argument("--fixed-head", help="combined mode: the producer must be exactly this checkout")
    who.add_argument("--pr", type=int, help="sibling mode: the producer must be this PR's live head")
    p.add_argument("--deadline-epoch", type=float, required=True)
    p.add_argument("--interval", type=float, default=60.0)
    p.add_argument("--retry-pause", type=float, default=10.0)
    p.add_argument("--status-file")
    a = p.parse_args(argv)
    producer = Producer(a.repo, a.fixed_head, a.pr, a.retry_pause)
    try:
        code, run, line = decide(producer, a.deadline_epoch, a.interval)
    except ApiError as e:
        code, run, line = API_ERROR, None, f"H4=NOT_RUN (GitHub API error while checking the H3 producer: {e})"
    if line:
        print(line, file=sys.stderr)
        if a.status_file:
            with open(a.status_file, "w") as f:
                f.write(line + "\n")
    if code == FOUND:
        print(run)
    return code


if __name__ == "__main__":
    sys.exit(main())
