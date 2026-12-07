# Agent instructions

These rules apply throughout this repository and to every delegated agent.

## Upstream communication boundary

- Keep issues, bug reports, reviews, plans, and implementation discussions in
  `qaspa-org/qaspa`.
- Do not publish issues, pull requests, comments, reviews, or discussions in
  upstream repositories as part of work on Qaspa.
- Do not mention or link Qaspa, this fork, its organization, branches, commits,
  pull requests, issues, or roadmap in upstream repositories.
- Avoid cross-repository issue/PR links and mentions that create automatic
  upstream timeline references revealing this fork. Record upstream provenance
  locally using plain commit SHAs and file paths instead.
- Reading upstream source, history, documentation, and existing reports is allowed.
  Read access does not authorize publication or contact with upstream maintainers.
- Report inherited upstream bugs as Qaspa issues. Include the source revision and
  path, impact, a narrow fix scope, regression acceptance, and estimated changed
  lines, complexity, and confidence. Keep selected synchronization regressions
  within their existing acceptance; track unrelated older defects separately.
- If Qaspa Issues or another local publishing surface is unavailable, retain a
  local draft or use an authorized Qaspa PR comment and report the limitation.
  Do not redirect publication to upstream or change repository settings.
- Pass these boundaries explicitly to helpers and external agents. A request to
  review, synchronize, or report bugs does not grant upstream publishing rights.
- Only an explicit owner instruction for the exact upstream action and destination
  can authorize an exception, including cleanup of a previously published report.
