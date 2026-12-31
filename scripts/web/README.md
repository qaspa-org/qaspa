# Qaspa web release tools

`sites.json` defines the build commands, output directories and input paths for docs and landing. PR checks and the production workflow call `build.py` with `docs` or `landing`; run `python3 -m unittest discover -s scripts/web/tests` to check the publication protocol and change selection.

On a push to protected `master`, each site is built and the publisher compares the candidate with that site's last published SHA. Unknown paths or an unavailable, invalid or non-ancestor baseline are treated conservatively as affecting the site. Shared inputs such as this directory affect both sites. A deployment receipt records the site, commit, artifact digest, release ID and previous release; the site's `/deployment-sha.txt` exposes its currently published commit without caching.

Maintainers can run **Qaspa web production** on `master` for `docs`, `landing` or both. This forces publication of the selected current build. To restore a retained release without rebuilding it, run **Roll back Qaspa web site** with the site, exact current release ID and verified target release ID from the receipts. Freeze new publications while investigating and resuming after a rollback; the next eligible publication can otherwise restore the newer site. The server configuration and recovery procedure are maintained in the private infrastructure runbook.
