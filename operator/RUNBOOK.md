# Qaspa operator runbook: node role, first operator (Goal Step 7)

One sequence for a teammate who has a macOS or Windows browser and no Linux PC: get a supported environment →
install → log in to Cockpit → start → diagnose → change settings → update A → B → recover → remove only your own test
resources. The contract behind every command is `operator/README.md`. Every command below is one the Operator fit or
update job runs (`.github/workflows/operator-fit.yml`, `operator/fit/`), unless the step says **reader-verified**
(CI cannot check it for you). Record your run with the form in section 11.

Supported target: Ubuntu 24.04, x86_64, systemd, one host, one administrator, one installation per host. A second
installation on the same host is **UNSUPPORTED** by design: its paths, unit names and ports are fixed (README §2).
The browser is only a client of that host.
Mining: the node + Bridge role is in section 9. The installed fit proves the software route with `miner-agent
--mining-mode bridge` and a node-template oracle: a submit that the Bridge accepted, a block that the node has, and
matching API and page counters. That is a **network-valid fixture block**, not an ordinary CPU share at the Bridge's
difficulty, not physical-device qualification and not a spendable reward. ASIC is out of scope here. The ordinary CPU
share stays **NOT RUN**: the Bridge's easiest share target is 2^224−1 (difficulty floor 1 in the unchanged `bridge/`),
so one share costs about 2^32 kHeavyHash evaluations on average, which a CPU on the 4-vCPU CI VM does not reliably
reach within a bounded fit step.

## 0. Prerequisites

- On the laptop: a GitHub account; the `gh` CLI, logged in (`gh auth login`). Artifact downloads need a login even
  though the repository is public. `scp` (built into macOS, and into Windows 10/11 OpenSSH).
- One environment, chosen from Goal §5. Do not buy or rent anything.

| Environment | What you can do | Notes |
|---|---|---|
| **CI only**: the Operator fit workflow on a GitHub-hosted `ubuntu-24.04` VM | Watch the full installed run, read the receipts, screenshots and Playwright traces | No browser access to that VM's Cockpit (no inbound network). Free for this public repository |
| **Local VM** you own: Ubuntu Server 24.04 x86_64 | Every step below, in your own browser | Windows x86_64: Hyper-V or VirtualBox. Intel Mac: UTM or VirtualBox. **Apple Silicon Mac**: only emulated x86_64 (UTM "Emulate"), which is slow and is not the qualified environment; prefer a Windows PC or the next row |
| An isolated guest on a shared Linux server the team already has | Every step below, over the permitted SSH/private channel | System changes only inside your own guest |

Local VM (reader-verified):
- Install Ubuntu Server 24.04 and tick "Install OpenSSH server". The first user the installer creates is your
  administrator: it may use `sudo`.
- Give the VM at least 2 GiB free disk beyond the OS (the installer refuses less), and a network mode in which the laptop
  reaches the VM's IP: bridged, host-only, Hyper-V Default Switch or UTM Shared Network. With VirtualBox NAT, forward
  ports 22 and 9090 instead.
- Take a VM snapshot after section 2. Reverting to it is the cleanest way to try again.

## 1. Get the artifacts, the seal and the commit

Use one **successful** Operator fit run on the PR head. It holds both artifacts: B (the head) and A (the head's parent,
sealed by its own tooling). Run on the laptop:

```sh
RUN=$(gh run list -R qaspa-org/qaspa -w "Operator fit" -b feat/operator-onboarding -s success -L 1 --json databaseId -q '.[0].databaseId')
HEAD=$(gh run view "$RUN" -R qaspa-org/qaspa --json headSha -q .headSha)
UPDATE_JOB=$(gh run view "$RUN" -R qaspa-org/qaspa --json jobs -q '.jobs[] | select(.name=="update") | .databaseId')
gh run view "$RUN" -R qaspa-org/qaspa --log --job "$UPDATE_JOB" | grep -oE '(A|B)=[0-9a-f]{40} seal [0-9a-f]{64}'
gh run download "$RUN" -R qaspa-org/qaspa -n "node-role-a-$HEAD" -D a
gh run download "$RUN" -R qaspa-org/qaspa -n "node-role-$HEAD" -D b
```

Expected: two lines, `A=<commit> seal <seal>` and `B=<commit> seal <seal>`, where B equals `$HEAD`; then
`a/qaspa-node-role-<A>.tar` and `b/qaspa-node-role-<B>.tar`. Artifacts are kept for 14 days. On Windows PowerShell,
write `$RUN = gh run list ...` and so on.

**Why the seal comes out of band.** Inside the tar, `artifact-inputs.sha256` lists the hash of every other file; the
seal is the SHA-256 of that list. A changed tar would carry its own matching list, so the seal and the commit must reach
you by another path than the tar. Here that path is the log the build jobs wrote. The run page's Summary shows the same
values ("Node-role artifact", "artifact A"). The verifier script comes from the commit itself, not from the tar. Limit:
all three channels are GitHub; the trust root is the GitHub run of the reviewed commit.

Copy the tars to the VM: `scp a/*.tar b/*.tar <admin>@<vm-ip>:`.

## 2. Prepare the host (once, on the VM)

This is the same preparation the fit VM gets. Paste the four values from section 1 first; later steps use them.

```sh
A=<A commit>; A_SEAL=<A seal>; B=<B commit>; B_SEAL=<B seal>
sudo apt-get update && sudo apt-get install -y --no-install-recommends cockpit-ws cockpit-system cockpit-bridge
sudo systemctl enable --now cockpit.socket
systemctl is-active cockpit.socket
```

Expected: `active`. `https://<vm-ip>:9090` shows the Cockpit login page; the browser warns about the self-signed
certificate. That warning is expected; continue. (The CI image also needs one `/etc/environment` adjustment, which a stock
host does not; see the workflow.)

## 3. Install A (the first trusted step)

```sh
curl -fsSLo verify-a.sh https://raw.githubusercontent.com/qaspa-org/qaspa/$A/operator/release/verify-node-role.sh
sudo bash verify-a.sh ~/qaspa-node-role-$A.tar /var/tmp/qaspa-node-role-$A "$A_SEAL" "$A" pq-devnet && \
sudo /var/tmp/qaspa-node-role-$A/built-cli/qaspa-operator install --from /var/tmp/qaspa-node-role-$A \
     --expect-seal "$A_SEAL" --expect-commit "$A"; echo "exit $?"
```

Expected: the verifier ends with `NODE_ROLE=VERIFIED <A> profile … operator_profile pq-devnet seal <A_SEAL> db …`;
nothing from the tar runs before that line. `/var/tmp/qaspa-node-role-$A` must not exist beforehand: the verifier
refuses an existing destination, and `&&` then stops the install, so nothing another account placed there is run. `install` prints JSON whose `operation` has action `install`, state `final` and
outcome `succeeded`, then `exit 0`. Any other result: stop and record it. A wrong seal, a changed byte or a
foreign installation is refused and installs nothing.

Within about two minutes:

```sh
qaspa-operator status | python3 -c 'import json,sys; s=json.load(sys.stdin); print(s["service"]["state"], s["chain"]["state"], s["chain"]["identity"]["match"], s["install"]["stage"], s["service"]["boot_enablement"])'
```

Expected: `running syncing True final enabled`, or `synced` in place of `syncing`. The node has no DNS seed and listens
on loopback, so with no peers and no miner it stays `syncing`, and its DAA score does not advance. Section 5 shows how to
make the DAA score advance.

## 4. Log in to Cockpit and open the page

1. Open `https://<vm-ip>:9090` and log in as the administrator.
2. If the top bar says **Limited access**, click it, enter your password, then **Authenticate**. The bar should then
   say **Administrative access**.
3. Open **Qaspa node** in the left menu.

Expected: under Service, State `running`, Start at boot `enabled` and an Invocation ID. Under Chain, State `syncing`
or `synced (observed)`, and Identity "matches expected …". Disk Available is in bytes. The freshness badge reads
`fresh`. Hiding a button is not the access control: a non-administrator can open the page, but every action is refused
by the helper (fit: viewer journey). To see this yourself, create `sudo adduser viewer`, log in as `viewer`, and press
**Restart node**: Access shows limited, the operation state is `rejected`, and the Invocation ID is unchanged.

## 5. Start, stop, restart

- Page, under Operation: **Start node**, **Stop node** and **Restart node**. They use the same detached operation and
  receipt as the Bridge buttons; the helper decides.
  - **Stop node**: action `stop`, `final`/`succeeded`, and Service `stopped`. Start at boot stays `enabled`.
  - **Restart node** while stopped: `final`/`refused` (exit 3 in `qaspa-operator op --id <ID>`), with the message
    "the unit is not running; restart would start it, use start explicitly". The node stays stopped.
  - **Start node**: `final`/`succeeded`, a new Invocation ID, and the identity matches again.
  - **Restart node**: `final`/`succeeded` and another new Invocation ID.
  The fit's browser journey presses all four on the installed page and checks each result independently: the helper's
  record for the page's operation ID, `systemctl is-active`, and the unit's InvocationID.
- Page, under Installation: Artifact commit is the recorded artifact. Running node binary is what the unit actually
  runs (`/proc/<pid>/exe`); it shows "(sealed; the recorded artifact)" or names the other artifact. Update transition
  and Recovery show a retained `install.update` (stage, target, error) and the console `update` command that
  continues it (section 9). They come from the installation record, not from the last operation, so they stay after
  later actions. The fit checks the real running binary against `/proc`. It checks a retained stage only through the
  page's renderer, with an injected record; the real retained stages are checked through `status` in the update and
  reboot jobs. A real retained stage rendered on the page is **NOT RUN**.
- Ownership: if the unit, the data directory or the installation record is not this installation's (for example a
  replaced unit at the same name), every node action and settings change is refused with exit 3, and nothing is touched
  (README §3). The fit checks this on the installed instance.
- Console:

```sh
sudo qaspa-operator act stop;  echo "exit $?"     # outcome succeeded; page: Service stopped, Chain unavailable
sudo qaspa-operator act restart; echo "exit $?"   # refused (exit 3): restart never starts a stopped unit
sudo qaspa-operator act start; echo "exit $?"     # outcome succeeded; identity matches again
```

Optional: make the DAA score advance with the fit's test miner. It is a test fixture, not part of the role, and it
mines to the published fixture payout. You will remove it again in section 10. The `fit-fixture-<HEAD>` artifact is
kept for 3 days: `gh run download "$RUN" -R qaspa-org/qaspa -n "fit-fixture-$HEAD" -D fixture`, then
`scp fixture/* <admin>@<vm-ip>:`. On the VM:

```sh
sha256sum --strict -c SHA256SUMS
sudo install -d -m 0755 /opt/qaspa-fit/bin && sudo install -m 0555 miner-agent /opt/qaspa-fit/bin/miner-agent
curl -fsSLO https://raw.githubusercontent.com/qaspa-org/qaspa/$B/operator/fit/qaspa-fit-miner.service
payout=$(curl -fsSL https://raw.githubusercontent.com/qaspa-org/qaspa/$B/testing/fixtures/pq_mining_h2_payout.json | python3 -c 'import json,sys; print(json.load(sys.stdin)["payout_address"])')
sed -e "s|@MINER_BIN@|/opt/qaspa-fit/bin|g" -e "s|@PAYOUT@|$payout|g" qaspa-fit-miner.service | sudo tee /etc/systemd/system/qaspa-fit-miner.service >/dev/null
sudo systemctl daemon-reload && sudo systemctl enable --now qaspa-fit-miner.service
```

Expected: `miner-agent: OK`. Within a minute the page's DAA score grows.

Reboot (optional for the human run): `sudo systemctl reboot`, log in again. Expected: `systemctl is-enabled
qaspa-node.service` → `enabled`, the unit active with a new Invocation ID, `sudo qaspa-operator status` shows the same
instance and identity, and the page logs in again. An operation that was in flight at the reboot reports `uncertain`
(exit 5); repeating its ID returns it and runs nothing; a new `act` is not blocked.

CI proves this in the `reboot` job: a disposable Ubuntu 24.04 cloud-image guest under QEMU/KVM on the hosted runner,
with stock Cockpit, the first trusted step for A (the parent commit, A's own verifier) and the helper from the sealed
artifact; then four power cuts and five reboots on the same guest and the same overlay disk, and a browser journey
([49147417078](https://github.com/qaspa-org/qaspa/actions/runs/49147417078) on `5a32d101`, the `reboot` job, everything
below; the run's `fit` job failed on a Cockpit page load, fixed in the next commit).

A power cut is SIGKILL of the QEMU process, `qemu-img check` of the overlay (clean every time), and QEMU started again
on the same disk. Three cuts come in the middle of a write: the helper is paused at that point with the test-only
`QASPA_OPERATOR_FAULT=pause:<stage>` (inert unless set), and the controller kills QEMU once the guest reports the pause.
The overlay uses `cache=writeback`: the SIGKILL keeps everything the host kernel already has, so what is lost is the
guest's page cache and qcow2 metadata that QEMU had not flushed, and QEMU flushes that on every guest flush. So fsynced
data survives and unsynced data may not, like a disk with a volatile write cache that honours flushes (`cache=unsafe`
would drop flushes and lose fsynced data too; `cache=none` only bypasses the host page cache, which the SIGKILL does
not touch). For each of these cuts the guest turns off its periodic and background writeback, and a canary written
the way node-bin was placed before `a8748706` (payload not fsynced, `SHA256SUMS` and the rename fsynced) must lose its
payload. It lost all of it at every cut (the four node-bin files and `node.env` came back as 0 bytes), so a missing
fsync in the helper would have shown.

- **Power cut during the install of A,** paused after node-bin placement and publication (record `placed`, unit
  published and enabled, not started, record not final). After it: the placed node-bin matches its `SHA256SUMS` and
  the sealed `kaspad`; the Cockpit page equals the sealed extraction; the record parses at `placed` and `status` shows
  it; the operation is `uncertain` (exit 5). The `systemctl enable` symlink is not synced by the helper and was not
  yet on disk at the cut (it is durable once the final record is written), so the boot did not start the node.
  Rerunning the same install finishes it: `final`/`succeeded`, unit enabled and running the sealed `kaspad` from the
  placed node-bin, no "differs from the sealed".
- **Power cut during an update A → B,** paused at `switched`: B's node-bin placed, record at `switching`, B's unit
  rendered and loaded, before the restart. After it: B's node-bin intact; the boot does not start the unverified B (the
  unit's activation check skips it: `Result=exec-condition`, no new main process, the reason in the journal); record and
  `status` report the unfinished update, the operation is `uncertain`, data marker, `node.env` and chain data are kept.
  The update to B again with a new ID recovers A instead of switching (same node DB; the node ran before the switch):
  `final`/`failed`, B not installed, record A with no `update`, A's unit installed, sealed A running with identity match.
- **Reboot during an update, stage `switching`:** a detached update A → B whose worker is parked at `switched`, with
  the node stopped by the operator before the update, then `systemctl reboot`. After it: the boot skips the unverified
  B (as above); the operation is `uncertain` (exit 5) and its ID returns `existing`; `status` shows `install.update`
  (`switching`, to B) with `install.artifact` A; a same-A reinstall is refused as "unfinished" with unit, record and
  invocation unchanged; the retry with a new ID recovers A and keeps the operator's stopped intent (`final`/`failed`, A's
  unit restored and loaded, nothing started); `act start` then runs sealed A. A new update to B (its publication failed
  on purpose with the test-only `QASPA_OPERATOR_FAULT=publish-cockpit`) leaves stage `finalizing` for the next round.
- **Reboot at stage `finalizing`:** after it B runs, `status` shows `install.update` (`finalizing`), the reinstall is
  refused again, and the retry finishes without a restart: record B with previous A and no `update`, helper link and
  Cockpit page B, `/proc/<pid>/exe` = sealed B `kaspad` = the recorded node-bin's `kaspad`, also after a new restart.
- **Operations in flight:** `systemctl reboot` once with a detached restart reserved but not yet taken (its worker
  parked at `worker-started`), once with the worker holding the lock and recording it as running (parked at
  `op-running`, before its `systemctl` call). The detached submission passes the test-only variable on to its worker.
  Parking replaced a SIGSTOP of the worker, which lost the race in run 49108466046.
- **Hard power loss:** right after a finished restart, with a detached restart in flight (worker parked at
  `op-running`). After it: the operations store parses with unique IDs and every record it shares with the snapshot
  before the cut unchanged; the finished record identical; the in-flight one `uncertain`; `instance.json`, unit,
  `node.env` and the data marker byte-identical; the node back on the sealed `kaspad` with the same sink and DAA
  score; new synchronous and detached restarts not blocked.
- **Power cut during a settings write:** `config set outpeers=9 --restart` paused right after `node.env` was written
  (before the restart and the final record). After it: `node.env` is the new revision and `node.env.prev` the previous
  one; the boot applied it (saved = effective = `/proc` cmdline `--outpeers=9`, `restart_required` false); the
  operation is `uncertain` and its ID returns `existing`; a new change on the current revision applies.
- **The Bridge set up and running:** `bridge setup` (enabled at boot, not started), `act start --service bridge`,
  Stratum listening; after `systemctl reboot` the Bridge is enabled and running from the boot (no operation started
  it), the same sealed `stratum-bridge`, unit and `bridge.yaml` byte-identical, `config show --service bridge` ok
  with `restart_required` false, `status` ownership `owned`, `matches_installed` true, `/api/stats` ok and
  `127.0.0.1:5555` listening.
- **Browser after the last reboot:** Playwright (Chromium) on the runner through the guest's forwarded Cockpit port, on
  the boot after the Bridge reboot. It runs a real PAM login and switches to administrative access through Cockpit's
  own dialog. It must observe that explicitly (or fail within 60 s); the guest's admin has passwordless sudo, so the
  dialog said "You now have administrative access." Then it checks the page: administrative access, identity, network,
  version and sync state equal to the helper's `status`, the unit's invocation, and the Installation section showing
  the installed commit and node-bin. It then restarts the node through the page: `final`/`succeeded`, a new
  invocation, the helper's record for the page's operation ID final with the RPC ready. No CSP violations and no
  external requests.

After every reboot or cut: same guest (machine-id, SMBIOS UUID, root file system, host keys) with a new boot ID; the
node unit active and running a sealed `kaspad` (`/proc/<pid>/exe` hash; enabled, except right after the install
cut as described); the operations store consistent; Cockpit PAM login and the expected sealed page. Each cut is one
point of one write, not a sweep over every point. **NOT RUN:** a cut between the two writes of a settings change
(`node.env.prev`, then `node.env`); a cut during the Cockpit page swap of an update (`finalizing`); a run with
`a8748706`'s syncs reverted (the canary repeats that placement in the same guest instead); and real hardware, another
hypervisor or another file system than the cloud image's ext4.

**Update support boundary** (README §5). Qualified: an update between two artifacts of the same profile with the same
node DB version, including B failing to start and A being recovered. A B start failure across a real node DB version
change is not qualified. No supported pair of versions with different DB versions exists in this PR. The helper
refuses a lower DB version than the data has seen, and an update across DB versions is outside the qualified scope.
That same-DB receipt does not qualify a payment-admission contract 1 → 2 cutover (#93). That needs an early
compatibility admission, or an explicitly separate fresh install, before the existing node is stopped.

## 6. Diagnose

| Question | Command or place | What to look for |
|---|---|---|
| What is wrong, and what do I do? | `qaspa-operator doctor` (`sudo` for the checks that need it) · page Diagnose | the verdict on the last line; every non-ok check prints its next action and the section of this runbook |
| Is it running, right chain, fresh? | `qaspa-operator status` · page Service/Chain | `service.state`, `chain.state` (`syncing`, `synced`, `identity_mismatch`, `unavailable`), `chain.identity.match`, `chain.peers`, `disk.available_bytes` |
| What did the node log? | `qaspa-operator journal --lines 100` · page Journal (last 40 lines) | errors near the last start |
| What did my action do? | `qaspa-operator op --id <ID>` · page Operation | `state` (`pending`, `final`, `uncertain`), `outcome`, `message` |
| Settings in force? | `qaspa-operator config show` | `saved` vs `effective`, `restart_required` |

Exit codes: 0 ok or pending, 1 failed, 2 invalid, 3 refused, 4 conflict, 5 uncertain, 6 unknown operation ID. A value
that cannot be read is shown as `unavailable` with a reason, never as zero.

## 7. Change a setting

Page, under Settings: type `11` as the new value of `outpeers`, tick **Restart the node to apply**, then press
**Apply settings**. Expected: the operation is `final`/`succeeded`. In the table, Saved and Effective are both 11, and
Restart required is `no`. Then set it back to `8` the same way.

Console, same effect:

```sh
rev=$(qaspa-operator config show | python3 -c 'import json,sys; print(json.load(sys.stdin)["revision"])')
sudo qaspa-operator config set outpeers=99 --base-revision "$rev"; echo "exit $?"            # invalid (exit 2), nothing written
sudo qaspa-operator config set outpeers=11 --base-revision "$rev" --restart; echo "exit $?"  # succeeded; effective 11
```

Without `--restart`, the value is saved and `restart_required` becomes true until the next restart. A stale
`--base-revision` is a conflict (exit 4) and changes nothing.

## 8. Update A → B, interrupted

The update job runs this case (update case 5). Here you interrupt the update on purpose, so that section 9 can recover
it. Submit it detached, wait until the switch begins, then kill only its own worker unit:

```sh
id=$(cat /proc/sys/kernel/random/uuid)
sudo qaspa-operator update --artifact ~/qaspa-node-role-$B.tar --expect-seal "$B_SEAL" --expect-commit "$B" --op-id "$id" --detach
sudo timeout 300 sh -c 'until grep -q switching /var/lib/qaspa-operator/instance.json; do sleep 0.2; done' && \
  sudo systemctl kill --signal=SIGKILL "qaspa-operator-op-$id.service"
qaspa-operator op --id "$id"; echo "exit $?"
```

Expected: within about 60 seconds, `op` reports the operation state `uncertain`, with exit 5. Repeating the same `update … --op-id
"$id"` returns `existing` and runs nothing. If `timeout` expired, or the kill came after the update finished
(`op` shows `final`/`succeeded`), then the interruption was not exercised. Record what `op --id "$id"` shows and
continue with section 9.

## 9. Recover

**Finish the interrupted update** with a new operation ID:

```sh
sudo qaspa-operator update --artifact ~/qaspa-node-role-$B.tar --expect-seal "$B_SEAL" --expect-commit "$B" \
     --op-id "$(cat /proc/sys/kernel/random/uuid)"; echo "exit $?"
readlink -f /usr/local/bin/qaspa-operator
```

Before running it, check `qaspa-operator op --id "$id"` from section 8. If it is still `pending`, wait until it is
not: a new request would conflict with its worker (exit 4). If it is `final`/`refused`, the update never switched
(A is unchanged): diagnose the refusal before retrying. If the host rebooted after section 8, B is not started and this
command does not finish the switch: it recovers A (`final`/`failed`, "B … was not installed", README §5); run the
update to B again afterwards.

Expected: `final`/`succeeded`, exit 0, and the link points to `/opt/qaspa/node-bin/<B>/qaspa-operator`. On the page, under Installation, Artifact commit is B and Previous artifact is
A. Identity still matches, and `outpeers` keeps your value. Only when the record already names B (section 8's update
finished, `op` showed `final`/`succeeded`) is this command refused with "already installed" (exit 3). The update job reaches this success through extra failure cases
first (5b, 6); this direct retry is the documented path (README §5).

A refused update changes nothing. For example, `--expect-seal` with one character changed is refused with "artifact
rejected" (exit 3).

**Web down (reader-verified).** Run the same operations without Cockpit:

```sh
sudo systemctl stop cockpit.socket cockpit.service
qaspa-operator status >/dev/null; echo "exit $?"; sudo qaspa-operator act restart; echo "exit $?"
sudo systemctl start cockpit.socket
```

Expected: `exit 0` twice, and after a reload the page shows that restart under Operation. The fit runs these CLI
commands, but never with Cockpit stopped.

**Node + Bridge (optional).** On the page: **Set up Bridge**, then **Start Bridge**. Expected: the Bridge is `running`,
its stats are observed, and the payout addresses are shown in full. The Stratum listener opens only when the node is
synced. Software mining through the Bridge is proved in the fit only as a network-valid fixture block with the
node-template oracle (see the top); an ordinary CPU share at the Bridge's difficulty is **NOT RUN**, even with
`min_share_diff=1` (see the top for why). ASIC: out of scope.

## 10. Remove only your own test resources

Remove what you created, and nothing else:

```sh
# on the VM
sudo chmod -R u+w /var/tmp/qaspa-node-role-$A && sudo rm -rf /var/tmp/qaspa-node-role-$A   # verified DEST of section 3
rm -f ~/qaspa-node-role-$A.tar ~/qaspa-node-role-$B.tar ~/verify-a.sh
# only if you did the optional parts of sections 4 and 5:
sudo loginctl terminate-user viewer; sudo userdel -r viewer
sudo systemctl disable --now qaspa-fit-miner.service && sudo rm /etc/systemd/system/qaspa-fit-miner.service \
  && sudo systemctl daemon-reload && sudo rm -rf /opt/qaspa-fit ~/qaspa-fit-miner.service ~/miner-agent ~/SHA256SUMS
```

Then remove the `a/`, `b/` and `fixture/` folders on the laptop. Expected: `qaspa-operator status` is unchanged. The
installed instance keeps running with the same Invocation ID.

**Uninstalling the instance itself means deleting your disposable VM**, or reverting it to the section 2 snapshot. That
is the only uninstall this runbook documents. There is no `uninstall` command, and a manual uninstall has not been
verified.

Never remove these while the instance exists. They are its state, and an update or rollback relies on them:

| Path | Why |
|---|---|
| `/var/lib/qaspa/node/` | node data and its ownership marker |
| `/var/lib/qaspa-operator/` | install record, operation records, lock |
| `/etc/qaspa/` | settings and the previous working copies |
| `/opt/qaspa/node-bin/*`, including A after the update | the installed and the previous sealed binaries |
| `/usr/local/bin/qaspa-operator`, `/usr/local/share/cockpit/qaspa/`, `qaspa-node.service`, `qaspa-bridge.service` | helper link, page, owned units |

Also never remove anything you did not create, even under the same paths or names. Never use `pkill`, `killall`, a
glob such as `rm -rf /var/tmp/qaspa-*`, or `prune`.

How CI does the same: the fit job and the update job each record every resource they create in a run manifest
(`/var/tmp/qaspa-fit-run-<run>/manifest.jsonl`, `operator/fit/run_manifest.py`). A cleanup step near the end of each job
removes exactly the open entries: in the fit job the two fit accounts, the fixture miner unit and directory, and the
verified DEST; in the update job the verified DEST of A and the fixture miner unit and directory (`update_checks.sh`
records its own scratch directories and removes them itself). The step checks three things. Foreign sentinels planted
before the run survive: a `/var/tmp/qaspa-fit-foreign.*` directory, a running non-Qaspa unit, and
`/opt/qaspa/foreign-sentinel`. A second concurrent run survives. A tampered manifest is refused. Afterwards nothing
recorded remains and the installed instance is unchanged (`operator/fit/cleanup_checks.sh`).

The cleanup step also runs after a failed or cancelled step (`if: always()`). It is a separate step, so it cannot make a
failed job pass, and a failing cleanup fails a job that had passed. After a failure, the open entries are whatever the
run had created when it stopped. Each must be removed or already absent, and nothing recorded may remain. The
sentinels, the installed instance's files and the concurrent run must be unchanged. Push runs exercise only the
passing path. The after-failure path runs in CI only on a manual dispatch with `inject_failure=fit` or
`inject_failure=update`, which fails that job on purpose once its fixtures exist. Both are recorded on `6d4b6691`:
[49092466674](https://github.com/qaspa-org/qaspa/actions/runs/49092466674) (`fit`: the job failed at the injected step,
its cleanup passed with 5 open entries handled) and
[49093963485](https://github.com/qaspa-org/qaspa/actions/runs/49093963485) (`update`: the job failed at the injected
step, its cleanup passed with 3 open entries handled). In both the tampered manifest was refused 12/12 and the concurrent
run was left intact, so the cleanup after a failed CI job is **PASS** for a failure at that point. A failure at another
step, and a cancelled job, are **NOT RUN**.

## 11. What to record (the independent human run)

The person who runs this should not be an author of PR #91. Fill this in and give it to the PR owner. Count waiting
separately from active work: CI queues, downloads, `apt`, and waiting for sync or update. A Playwright PASS is not this
receipt.

```text
Runner: <name> · independent of the authors: yes/no · date · runbook commit: <sha>
Laptop OS + browser/version · environment (CI only / local VM: hypervisor, image, arch, vCPU/RAM/disk / shared guest)
Operator fit run URL · A commit + seal · B commit + seal

| Section | Start–end | Active min | Waiting min (what) | Attempts | Result PASS/FAIL/NOT RUN | Errors (exact text) | Help received (from whom, what) |
| 0–2 environment, artifacts, host |  |  |  |  |  |  |  |
| 3 install A                      |  |  |  |  |  |  |  |
| 4 Cockpit login, page            |  |  |  |  |  |  |  |
| 5 start / stop / restart         |  |  |  |  |  |  |  |
| 6 diagnose                       |  |  |  |  |  |  |  |
| 7 settings                       |  |  |  |  |  |  |  |
| 8 update A → B, interrupted      |  |  |  |  |  |  |  |
| 9 recover (+ web down)           |  |  |  |  |  |  |  |
| 10 cleanup                       |  |  |  |  |  |  |  |
Totals: active … min · waiting … min · attempts … · help events …
Deviations from the runbook, and steps you could not run (with the reason):
```
