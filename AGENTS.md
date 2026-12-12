# Agent instructions

These rules apply throughout this repository and to every delegated agent.

## Pull request merge strategy

Choose the merge method from the PR's role and commit topology; do not apply one method mechanically to every PR. First inspect the actual base/head branches, merge base, commit graph, whether the branch is stacked/shared, repository merge settings, required checks and branch protection. Never change branch protection or bypass required checks to make a chosen method possible.

- **Squash merge — default for a self-contained feature/fix PR into its target branch.** Use when the PR is one reviewable delivery unit and its branch commits are mostly iterative implementation, fixups, formatting or review corrections. The resulting single commit should have a clear message and preserve the PR as the review/audit unit. This is especially appropriate when the individual branch commits are not intended as independently maintained/reverted releases.
- **Merge commit — default for branch integration and stacked-PR topology.** Use when merging a parent/base branch into a child branch, combining independently evolving workstreams, preserving meaningful commit ancestry, or when downstream branches/review evidence depend on original commit SHAs. Keep the merge boundary visible; do not squash away the ancestry of an integration merge.
- **Rebase merge — selective option, not the default.** Use only when the PR contains a deliberate, clean, independently meaningful linear commit series, there are no merge commits or shared-branch SHA dependencies to preserve, and the repository's policy permits rebase. Never rebase a branch that other active branches or collaborators depend on.

Before merging, answer: (1) Is this a feature delivery or a branch integration? (2) Are the individual commits valuable history or just iteration? (3) Does another open PR depend on this branch's original SHAs? (4) Will the method preserve the intended ancestry and review evidence? Prefer the least surprising method that preserves the required history. PR size or commit count alone is not a decision rule.

After a squash merge, the source branch will not be an ancestor of the target branch; a compare may show the old branch as ahead/diverged even though its complete PR diff is already in the target. Do not merge that branch into the target a second time. Verify the PR's merge commit and compare the merge commit/tree with the target. Retire/delete the old branch only as a separate, deliberate cleanup after checking for dependents.

## Qaspa plan and research navigation

Before starting an implementation, review the current repository-local source of truth:

1. `docs/product/STATUS.md` — dated PR heads, exact checks and accepted/open directions. Re-check moving PRs and exact SHAs before acting.
2. `docs/product/QASPA_MVP.md` and the relevant `docs/product/phases/PHASE_*.md` — accepted scope and implementation order.
3. `docs/product/LAUNCH_READINESS_CHECKLIST.md` — what must be evidenced before Public Testnet and Mainnet.
4. `docs/product/DECISION_REGISTER.md`, `OPEN_DECISIONS.md` and `RISK_REGISTER.md` — owner decisions, closure evidence and failure boundaries.
5. `docs/product/research/README.md` — current research register, decision-facing reports and historical/superseded experiments.
6. `docs/product/PRIORITIES_AND_EVOLUTION.md` — current priority map, full-PQ claim boundaries and later-stage options; a navigation aid, not another normative plan.

Research reports are evidence, not normative protocol specifications. Do not turn a research question or recommendation into a new D-item, package, CI gate, consensus field or implementation branch without an explicit owner decision. Preserve historical reports for provenance, but use the current index and decision-facing evidence instead of stale queued/failed status lines.

**Owner-assigned cryptographic review (12 December 2026):** follow `docs/product/DECISION_REGISTER.md#1b-owner-assigned-cryptographic-review`. The owner assigns this review to the assistant/internal reviewers and does not require an external auditor. Do not block on external-auditor availability or interpret older crypto-review wording as a procurement requirement. Preserve the substantive threat-model, source, implementation and composition review, disclose unresolved assumptions, and do not describe internal/AI-assisted review as external certification. This instruction does not remove required checks, independent node/operator evidence or existing release authorization boundaries.

**RQ-18 mining launch/pool research and RQ-19 network bootstrap/routing research are source collection only.** The accepted Stage B sequence remains solo-first, with pool accounting later after the PQ reward E2E. Do not infer that solo-only Mainnet is approved, and do not build a pool/sharechain, slow-start, whitelist, identity cap, new PoW mitigation, seed infrastructure or peer allowlist before the relevant owner decision. Distinguish pool-operator share, template authority, underlying hardware ownership, rented hashpower, node count, operator/ASN diversity and actual network paths. Bitcoin/Kaspa sources are comparison evidence, not Qaspa-specific thresholds. **Do not treat inherited Kaspa GENESIS, DNS seeders, NetworkId/HRP, ports or the current P2P network-name handshake as Qaspa's independent launch identity.** The 8 Dec RQ-19 source audit records this as an existing P0-03/G1 gap; agents must not claim Public Testnet/Mainnet readiness until the approved fresh-genesis/Chain-ID contract, Qaspa-specific seeds and cross-network rejection evidence are qualified. Do not invent or independently redesign that contract; follow the normative P0-03/Decision Register. The Research Library and Public Testnet/Mainnet checklist record the source evidence and release decision boundary.

## Ownership-first product vision

The owner-approved [public vision](README.md#ownership-first-why-start-with-a-pq-genesis) and [five-network evidence dossier](docs/product/research/LEGACY_L1_PQ_TRANSITION_ECONOMICS_2026-12-11.md) explain why Qaspa is building independent PQ-native digital cash. Treat compulsory migration under threat of permanent loss of spendability as a major structural risk to financial sovereignty, not merely a performance or UX inconvenience. Inactivity is not abandonment; preserving a recorded balance is not the same as preserving control.

When explaining Qaspa, clearly emphasize the intended advantages: strict PQ payment/change/reward authorization from a fresh independent genesis, no inherited classical-wallet migration debt or copied classical monetary distribution, fair launch, independently verifiable PoW/blockDAG, owner-controlled custody and later compatible privacy by choice. Use the existing evidence dossier for factual comparisons; distinguish general cryptographic sunset from discretionary freezing, and distinguish proposals, implemented historical precedents and measured results. Be confident about this product direction without inventing current quantum compromises, inevitable competitor failure, proven network-wide PQ security or an absolute promise against every future upgrade. This is strategic guidance, not a new consensus rule, acceptance gate or change to the approved B → A scope.

## No tagging or notifying the original Kaspa project

- **Never tag, @mention, notify, or directly address the original Kaspa project or its maintainers in any Qaspa issue, pull request, review, review thread, or comment. This prohibition is strict by default.**
- Do not use GitHub `@username` mentions for Kaspa maintainers/contributors, the original Kaspa organization, or upstream bots; do not link to or cross-reference original Kaspa issues, pull requests, discussions, commits, or repositories in Qaspa issue/PR conversations.
- Do not create cross-repository references that notify upstream or expose Qaspa activity through an upstream timeline. Do not tag upstream merely to report an inherited bug, request review, ask a question, or provide provenance.
- In Qaspa issue/PR/review conversations, keep inherited-source provenance to plain-text commit SHAs and repository-relative file paths; do not add upstream URLs, clickable cross-repository references, issue/PR numbers, or @mentions. Existing legal/source-attribution links in README/NOTICE are non-notifying references and must be preserved; never turn them into tags or conversation cross-links.
- Reading original Kaspa source, history, documentation, and public discussions remains allowed. Reading does not authorize tagging, contacting, or publishing there.
- Only a later explicit owner instruction naming the exact upstream recipient and exact action may create a narrow exception. Until then, do not tag upstream under any circumstances.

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
