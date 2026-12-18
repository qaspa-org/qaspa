# Non-author RUNBOOK pass: checklist and result sheet

G7 and G9.9 ask for one execution of [`RUNBOOK.md`](RUNBOOK.md) by a person who did not write it. Until then
`RUNBOOK.md` says "NOT RUN", and so do `EVIDENCE.md` (G9.9) and the receipt (G7). This page is the brief for that
person and the form for the result. It adds no procedure: every command is in `RUNBOOK.md`.

**What the pass proves:** a person who did not write `RUNBOOK.md` can install, run, back up, restore and resume the
services with the Rust writer by following that file alone. CI runs the same blocks automatically through
`rehearse.sh`. CI cannot show that a reader understands the text, finds the inputs or notices a missing step.

**Who:** anyone except the author of `RUNBOOK.md` and of the Rust writer branch. The owner or someone the owner
delegates. On 17 December 2026 the owner took this pass. Until the filled sheet is linked, it stays NOT RUN.

## Ground rules

1. Follow `RUNBOOK.md` from the top. Run each `<!-- step: NAME -->` block exactly as written, in order, in one shell
   started with `bash --norc -euo pipefail`. Copy, do not retype.
2. Do not read the scripts, CI workflows or receipts for hints. The test is whether the runbook alone is enough.
3. If you need anything the runbook does not give you, that is a **defect**, even when the fix is obvious. This
   includes an extra command, a missing input, an unclear sentence or a wrong expectation. Record it in the defect
   table below (time, step, exact command, output), work around it in the least invasive way and say how.
4. If a step fails and the runbook does not say what to do, stop. Record it and escalate (§15); do not improvise a
   repair.
5. Use only disposable data. Nothing in this pass touches a shared or production database or node.

## Inputs for the current head

Bundle of #98 at `182c7aaa`, sealed by CI run
[50018777111](https://github.com/qaspa-org/qaspa/actions/runs/50018777111). Both CI rehearsals of it passed
(clean install and closed pilot). The artifacts expire on 17 March 2027.

| `RUNBOOK.md` §0 input | Value |
|---|---|
| `QASPA_BUNDLE_TAR` | `qaspa-release-bundle.tar` from artifact `qaspa-release-bundle-182c7aaacea38696da96a8b2bea26bb1a6e06f3b` |
| `QASPA_EXPECT_COMMIT` | `182c7aaacea38696da96a8b2bea26bb1a6e06f3b` |
| `QASPA_EXPECT_SEAL` | `1556f7dc1a1fa33cbf404f3571b1cf182574d6b217cf0849068484ca371d548e` (the job summary of the same run prints it) |
| `QASPA_HOME` | a new empty directory, e.g. `/srv/qaspa` |
| `QASPA_DATABASE_URL` / `QASPA_RESTORE_DATABASE_URL` | a disposable PostgreSQL 15+ role with `CREATEDB` and an empty database. The restore name must not exist yet |
| `MINER_PAYOUT_ADDRESS` | any `pq-devnet-1` address. Without your own wallet, use public test corpus key 0: `qaspa-dev11qvqcut7vj7e6ff2c4rk0xd03l37lhggd7mzq75qyeffavwfd8m6tkj8u7j3` (its keys are public; never hold value) |

```text
gh run download 50018777111 -R qaspa-org/qaspa -n qaspa-release-bundle-182c7aaacea38696da96a8b2bea26bb1a6e06f3b -D <dir>
```

If #98 moves on before the pass, take the same artifact from the newest green "Services release bundle" run of the
#98 head and its seal from that run's summary. Fill in the commit and seal you actually used below.

**Host:** a fresh Ubuntu 24.04 **x86_64** VM, with no other Qaspa state. About 4 vCPU, 8 GB RAM and 20 GB disk is
enough for this profile. It needs outbound access to PyPI and npm. A local VM is fine; no paid infrastructure is
needed. The host software is listed in `RUNBOOK.md` §0. Installing it is part of the pass: note anything §0 left out.

Expect about 1–2 hours, mostly the first install and reading.

## Result sheet

Use PASS, FAIL, NOT RUN (with a reason) or DEFECT (passed only after a deviation in the defect table).

| # | `RUNBOOK.md` | What must hold | Result | Notes |
|---|---|---|---|---|
| 1 | §0 `prerequisites` | the block passes on the fresh host | | |
| 2 | §1 `fetch` | ends without `BUNDLE REJECTED`; `$QASPA_HOME/bundle` exists | | |
| 3 | §1 `verify` | `verify` passes; the profile line shows `pq-devnet-1`, its Genesis and the schema; the components list includes `qaspa-indexer` | | |
| 4 | §1, negative (optional) | a copy of the tar with one byte changed is rejected by `fetch` and nothing is left behind | | |
| 5 | §2 `install` | venvs and `npm ci` succeed; no `not found` from `ldd` | | |
| 6 | §3 `configure` | prints `PREFLIGHT=STATIC_OK`; `services.env` is mode 600 | | |
| 7 | §4.1 `start-node`, `preflight` | node DAG info prints; live preflight passes | | |
| 8 | §4.1 `mine` | `node_dag` shows the block count grew | | |
| 9 | §4.2 `migrate` | prints the schema version the bundle expects | | |
| 10 | §4.2 `start-indexer` | log has `Node has the expected genesis` | | |
| 11 | §4.2 `wait-indexed` | prints `indexer cursor is the node sink` | | |
| 12 | §4.3 `start-api`, `check` | `/ready` is `ready`, `history_from_genesis` true, cursor is the sink | | |
| 13 | §4.3 `start-socket`, `start-explorer` | both answer; in a browser the Explorer's latest block matches `check` | | |
| 14 | §4.4 wallet CLI | `get-block-dag-info` matches `node_dag`; Genesis block is returned | | |
| 15 | §6 `backup` | dump, `identity-*.txt` (non-empty) and `latest.dump` exist | | |
| 16 | §7 `restore` | identity `diff` is empty; preflight on the restored DB passes | | |
| 17 | §8 `resume-restored` | prints `restored index resumed to the node sink` | | |
| 18 | §8 make restored DB live (optional) | the five listed steps pass on the restored DB | | |
| 19 | §9 abrupt node kill | `kill -9` the node, `start-node`, then `wait-indexed` and `check` pass with no manual DB step | | |
| 20 | §10 wrong chain (optional) | e.g. a wrong `EXPECTED_GENESIS_HASH` in a copy of `services.env`: preflight refuses with the message in the table | | |
| 21 | §11 stale view | `stop_service indexer`, then `mine` with `MINE_SECONDS=660` (`stale` needs a lag above `READY_MAX_DAA_LAG`, default 600, and `mine` runs at about 1 block/s). `/ready` shows `not_ready` with `freshness: stale`; `start-indexer`, `wait-indexed`, `check` then pass | | |
| 22 | §12 incident preservation | the block creates `incident-*` with logs, run, ready and node-dag | | |
| 23 | §13–§14 wallet restore and payment | needs a wallet owner with the `pq` CLI. If not available: NOT RUN | | |
| 24 | §4.5 `stop` | every service stops; no process is left (`pgrep -a kaspad`, `qaspa-indexer`, `api`, `gunicorn`, `node`) | | |
| 25 | reading | §15 tells you where to escalate and you could act on every error message you saw | | |

### Defects and deviations

| Time (UTC) | Step | Exact command | Output (or log file) | What was missing or wrong | Workaround used |
|---|---|---|---|---|---|
| | | | | | |

### Run record

| Field | Value |
|---|---|
| Executed by (not the author) | |
| Date | |
| Commit and seal used | |
| Host (OS, arch, vCPU, RAM) | |
| Total time | |
| Overall | PASS / PASS with defects / FAIL |

Attach `$QASPA_HOME/logs/`, `$QASPA_HOME/backups/identity-*.txt` and `ready.json`. Do **not** attach
`services.env` or any backup that holds credentials.

## After the pass

The author fixes each recorded defect in `RUNBOOK.md` (and in `rehearse.sh` when the block changed), and CI reruns the
literal blocks. The person who did the pass rechecks only the steps that changed. The NOT RUN lines in `RUNBOOK.md`,
`EVIDENCE.md` G9.9 and the receipt G7 are then replaced with a link to the filled sheet. Steps marked NOT RUN stay
listed as such there.
