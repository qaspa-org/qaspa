# Non-author RUNBOOK pass: checklist and result sheet

G7 and G9.9 ask for a non-author execution of [`RUNBOOK.md`](RUNBOOK.md). The completed 18 December 2026
operator-session result below is historical evidence for bundle `9523acb2`, **PASS with defects**. It is not a
qualification of the current candidate or the revised runbook. A fresh independent human repeat remains open.

**What the pass records:** following the runbook to install, run, back up, restore and resume services with the
Rust writer, including the deviations below. CI runs the literal blocks through `rehearse.sh`; neither an
automated CI run nor an owner-delegated operator session establishes an unfamiliar human's independent repeat.

**Who for the remaining repeat:** someone other than the runbook and implementation authors, using a new
reviewed bundle and recording its exact source, seal, environment and any deviations.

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

## Historical inputs from the original brief

The brief initially selected bundle #98 at `182c7aaa`; the executed pass used `9523acb2` as recorded below.
These pins are historical, not the current candidate. The original bundle was sealed by CI run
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

For a new repeat, select a reviewed bundle and its out-of-band seal from the matching successful release run.
Record the exact commit and seal separately; do not overwrite the historical result below.

**Host:** a fresh Ubuntu 24.04 **x86_64** VM, with no other Qaspa state. About 4 vCPU, 8 GB RAM and 20 GB disk is
enough for this profile. It needs outbound access to PyPI and npm. A local VM is fine; no paid infrastructure is
needed. The host software is listed in `RUNBOOK.md` §0. Installing it is part of the pass: note anything §0 left out.

Expect about 1–2 hours, mostly the first install and reading.

## Result sheet

Use PASS, FAIL, NOT RUN (with a reason) or DEFECT (passed only after a deviation in the defect table).

| # | `RUNBOOK.md` | What must hold | Result | Notes |
|---|---|---|---|---|
| 1 | §0 `prerequisites` | the block passes on the fresh host | PASS |  |
| 2 | §1 `fetch` | ends without `BUNDLE REJECTED`; `$QASPA_HOME/bundle` exists | PASS |  |
| 3 | §1 `verify` | `verify` passes; the profile line shows `pq-devnet-1`, its Genesis and the schema; the components list includes `qaspa-indexer` | PASS | schema 5; `qaspa-indexer` in the components list |
| 4 | §1, negative (optional) | a copy of the tar with one byte changed is rejected by `fetch` and nothing is left behind | PASS | one byte changed at offset 100000000: `fetch` printed `BUNDLE REJECTED`; no `bundle` directory left |
| 5 | §2 `install` | venvs and `npm ci` succeed; no `not found` from `ldd` | PASS | no `not found` from `ldd` |
| 6 | §3 `configure` | prints `PREFLIGHT=STATIC_OK`; `services.env` is mode 600 | PASS | `STATIC_OK`; `services.env` mode 600 |
| 7 | §4.1 `start-node`, `preflight` | node DAG info prints; live preflight passes | PASS |  |
| 8 | §4.1 `mine` | `node_dag` shows the block count grew | PASS | block count 0 -> 60 |
| 9 | §4.2 `migrate` | prints the schema version the bundle expects | PASS | schema 5 |
| 10 | §4.2 `start-indexer` | log has `Node has the expected genesis` | PASS |  |
| 11 | §4.2 `wait-indexed` | prints `indexer cursor is the node sink` | PASS |  |
| 12 | §4.3 `start-api`, `check` | `/ready` is `ready`, `history_from_genesis` true, cursor is the sink | PASS | `ready`, `history_from_genesis` true, cursor is the sink |
| 13 | §4.3 `start-socket`, `start-explorer` | both answer; in a browser the Explorer's latest block matches `check` | PASS | opened in a browser (Playwright, second run, port-forwarded): the home page showed `Index current`, node DAA 60 and the latest block `e48c634c…7644e530` at blue score 60, equal to the cursor and sink that `check` printed |
| 14 | §4.4 wallet CLI | `get-block-dag-info` matches `node_dag`; Genesis block is returned | DEFECT | passed only under a pseudo-terminal, see defects |
| 15 | §6 `backup` | dump, `identity-*.txt` (non-empty) and `latest.dump` exist | PASS |  |
| 16 | §7 `restore` | identity `diff` is empty; preflight on the restored DB passes | PASS | identity diff empty; preflight passed |
| 17 | §8 `resume-restored` | prints `restored index resumed to the node sink` | PASS |  |
| 18 | §8 make restored DB live (optional) | the five listed steps pass on the restored DB | PASS | second run: stop api and indexer, `services.restore.env` as `services.env`, `preflight`, `start-indexer`, `wait-indexed`, `start-api`, `check` passed; the payment's balance was served from the restored DB |
| 19 | §9 abrupt node kill | `kill -9` the node, `start-node`, then `wait-indexed` and `check` pass with no manual DB step | PASS | `kill -9`, `start-node`, `wait-indexed`, `check`; no manual DB step |
| 20 | §10 wrong chain (optional) | e.g. a wrong `EXPECTED_GENESIS_HASH` in a copy of `services.env`: preflight refuses with the message in the table | PASS | wrong `EXPECTED_GENESIS_HASH`: preflight refuses with the Genesis message |
| 21 | §11 stale view | `stop_service indexer`, then `mine` with `MINE_SECONDS=660` (`stale` needs a lag above `READY_MAX_DAA_LAG`, default 600, and `mine` runs at about 1 block/s). `/ready` shows `not_ready` with `freshness: stale`; `start-indexer`, `wait-indexed`, `check` then pass | PASS | `not_ready`, `freshness: stale`; recovered after `start-indexer` |
| 22 | §12 incident preservation | the block creates `incident-*` with logs, run, ready and node-dag | PASS | logs, run, ready.json, node-dag.txt |
| 23 | §13–§14 wallet restore and payment | needs a wallet owner with the `pq` CLI. If not available: NOT RUN | PASS | second run, `pq`: wallet created, batch exported, verified and covered; restored into a clean profile with `pq restore`; the balance of 238 outputs was seen; payment sent. A restored wallet needed a second covered batch before `pq send` (see defects) |
| 24 | §4.5 `stop` | every service stops; no process is left (`pgrep -a kaspad`, `qaspa-indexer`, `api`, `gunicorn`, `node`) | PASS | all services stopped (the leftovers `pgrep` showed were zombies of the test container, whose PID 1 did not reap) |
| 25 | reading | §15 tells you where to escalate and you could act on every error message you saw | NOT RUN | not assessed |

### Defects and deviations

| Time (UTC) | Step | Exact command | Output (or log file) | What was missing or wrong | Workaround used |
|---|---|---|---|---|---|
| 18 Dec 2026 | §4.4 wallet CLI | `printf '...' \| $B/built-cli/kaspa-cli` | `Cli error No such device or address (os error 6)` | the runbook does not say that `kaspa-cli` needs a TTY | ran the same commands under `script -qec` (pseudo-terminal); fixed in `RUNBOOK.md` §4.4 |
| 18 Dec 2026 | §4.3 `GET /info/blockdag` (observation) | `curl $API_URL/info/blockdag` | `networkName` is `qaspa-mainnet` while the node reports `kaspa-devnet`; `blockCount` 60 vs 59 on the node | not a runbook step; unexplained | none; to be checked by the Services owner |
| 18 Dec 2026 | §13 wallet | `pq send ...` in the restored wallet | `send: No covered Change payment key is available: generate a new batch and verify its backup` | `RUNBOOK.md` §13 does not say that a restored wallet needs a new covered batch with enough change keys before sending | `pq keys generate 2 3 1`, `pq backup export`, `verify`, `custody` for batch 1, then `pq send` passed |

### Run record

| Field | Value |
|---|---|
| Executed by (not the author) | an operator session at the owner's request (not a human who had never seen the project) |
| Date | 18 December 2026 |
| Commit and seal used | `9523acb22b8021a7c5ad03736f8c2b2843100b06`, seal `48faea13a9c02708fbab4e969c4983549483ecf14777a42f77343a9a717a8789` (CI run 50132482680) |
| Host (OS, arch, vCPU, RAM) | Ubuntu 24.04 container on a native x86_64 Linux host (20 vCPU, 62 GB RAM), PostgreSQL 16.16. A first run under x86_64 emulation on arm64 stopped at §8: `pidfd_open` is not implemented there, so it is not a valid host |
| Total time | about 1 h 10 min, of which 11 min is the §11 mining |
| Overall | PASS with defects. Step 25 not assessed; §14: payment `75217fd0…c7c` accepted at blue score 301, API balance of the receiving address 100000000 |

Attach `$QASPA_HOME/logs/`, `$QASPA_HOME/backups/identity-*.txt` and `ready.json`. Do **not** attach
`services.env` or any backup that holds credentials.

## Current-runbook follow-up to the recorded defects

The TTY requirement is now explicit in RUNBOOK §4.4. Section 13 requires available covered change keys before
another payment and names the existing generate/export/verify/custody sequence when a fresh batch is needed.
The current `/info/blockdag` contract reports the indexed bound network name and indexed observations, not the
node's live virtual block count; `/ready` owns live identity and freshness. The historical network-name/count
observation above remains unchanged. These corrections need a new exact-source operator exercise.

## After the pass

The author fixes each recorded defect in `RUNBOOK.md` (and in `rehearse.sh` when the block changed), and CI reruns the
literal blocks. The person who did the pass rechecks only the steps that changed. The NOT RUN lines in `RUNBOOK.md`,
`EVIDENCE.md` G9.9 and the receipt G7 are then replaced with a link to the filled sheet. Steps marked NOT RUN stay
listed as such there.
