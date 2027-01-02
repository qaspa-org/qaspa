# Qaspa static web publication

The production workflow builds docs and landing independently from an exact
`master` commit. Pull requests use the same `scripts/web/build.py` commands
without production credentials; landing PR checks exercise both the local DAG
fixture and the production Explorer configuration with intercepted navigation. The site map is `scripts/web/sites.json`. Unclassified changes,
missing version markers and non-ancestor baselines conservatively trigger a
publication. A public baseline is used to skip a site only when it agrees with
the active server release; an obsolete master run is skipped after it obtains
its per-site publication slot.

Production publication remains disabled until the owner configures protected
master and the master-only `docs-production` and `landing-production`
environments. Each environment needs its own `DEPLOY_SSH_KEY` secret and the
independently verified `DEPLOY_KNOWN_HOSTS` and `DEPLOY_HOST_FINGERPRINT`
variables. Once the reviewed host setup and restricted-key preflight pass, the
owner enables the `QASPA_WEB_AUTODEPLOY_ENABLED=true` repository variable. The
publish job separately checks that master is protected. No secrets are needed
for builds or PR checks.

A manual run of **Qaspa web production** selects `docs`, `landing` or `both`
from current master. It cannot publish an older branch or rerun an obsolete
master revision; a known active release must also be an ancestor of the candidate. **Roll back Qaspa web site** takes the exact retained verified
release ID and the expected currently active release ID, as recorded in the
publish receipt. This compare-and-swap check prevents a stale rollback rerun
from replacing a newer deployment. If a connection fails, first inspect the
restricted server status, host journal and public `/deployment-sha.txt`; do not
assume the operation failed or replay it blindly.

A rollback does not stop a later publish from restoring a change still present
on master. Before rolling back, set `QASPA_WEB_AUTODEPLOY_ENABLED` to `false`,
let active publications finish, cancel any queued publications and inspect the
restricted status. The rollback workflow remains available with the flag off.
After rollback, revert or fix master before enabling automatic publication again.

The Hetzner installation, initial legacy roots, strict SSH preflight, Caddy
migration and recovery procedures are maintained in the private platform
infrastructure runbook `docs/runbooks/qaspa-static-autodeploy.md`. After a
release verify the public marker and routes as well as the Actions result;
successful build or merge alone does not prove publication.
