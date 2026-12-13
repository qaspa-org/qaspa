# Qaspa landing — live BlockDAG and network counters

**13 December 2026 · Owner requested implementation, E2E and merge.** This is an application-only extension to the existing landing and the existing read-only services projection. No consensus, launch, wallet, mining, indexer schema, new process, or public network decision. Do not deploy to the running pilot from this PR.

## 1. Exact baseline and evidence

- Existing landing PR #89 at `28851407edcc7cb2c18383346e4663080888a2c6` has 11 successful checks, including visual QA run 49001837893: desktop/mobile, dark/light, 8 screenshots and result.json artifact 16628312587. Its description is stale. Land the baseline separately if current checks and review allow; #97 builds on it, never restores the older hero or video.
- The landing is a static Next export in `ladning/` (React 19, TS 7, no Next server routes). Current hero has no graph or fullscreen component; implement one shared renderer, not two different visualizations. Use the current visual style.
- Existing Go API at inspected master `ab0b29e8b34604903d37ed67c780f580dd5bfb31`: `/blocks` summaries omit parent hashes; `/blocks/{hash}` merges parent levels and tolerates parent-query failure; `/blocks-from-bluescore` currently maps list rows without parents. `/info/blockdag` has hardcoded network label and SQL COUNT(*) of stored blocks, not a verified cumulative lifetime mined count. Existing /ready checks indexed history, expected genesis and node freshness. No client should infer network identity from legacy info endpoints.
- Existing Flutter DAG layout (`testnet/admin_flutter/packages/features/dag/dag_presentation/lib/src/layout/dag_layout.dart`) ports the KGI DAA grouping/zigzag positioning. KGI at `85da9f7227a49a34fa856cc02acaf79cb31dec87` uses rounded block sprites, connected edges and a timeline; its full renderer tightly couples legacy Pixi 6/CreateJS, global theme and network source. Port the small existing layout math and KGI visual primitives to native SVG for the bounded window; preserve ISC attribution. No Pixi/Flutter/MUI runtime, no second layout or decorative fake graph.

## 2. Product / visual scope

Hero stays intact. Insert a responsive “Live BlockDAG” panel immediately after it. Small map previews the real current window, with actual parent edges, compact status and last observed time. Color is a visual identity only (no red/blue or selected-chain claim unless sourced). Stable hash keys; recent blocks appear with a restrained opacity transition; no simulated moving blocks. Existing theme tokens, rounded cards, mobile overflow contained by SVG viewBox. On desktop the expand affordance may be quiet until hover/focus, but always available via keyboard and on touch. The entire graph is not a nested button. Expanded native modal uses the identical SVG component and the same snapshot; no second source subscription. Close via explicit button and Escape, restore focus. Full mode: zoom in/out, pan left/right/up/down, return to latest, select a visible block, inspect hash, DAA, timestamp and direct parents. No arbitrary historical lookup, search or explorer replacement. Native dialog occupies viewport; Fullscreen API not required.

Counters alongside graph:
- **Indexed blocks**: actual COUNT(*) of the existing index (includes stored genesis; may decrease after reset/pruning, not “all blocks ever mined”). Decimal string, display with grouping, no fabricated interpolation.
- **Latest indexed DAA score**: score of newest visible indexed block, not total blocks or confirmations.
- **Blocks shown**: count of blocks in returned window.
- Source label “Qaspa DevNet · controlled development network”, last successful snapshot, live / delayed / unavailable / loading. If never connected no diagram or numeric fake; if stale retain last known snapshot and mark stale. Actual mining stopped vs API disconnected not inferred from unchanged numbers. No price, TPS, hashrate or public mainnet claim. Optional rate and lifetime count deferred until a reliable defined source exists.

## 3. Small architecture and one data flow

```
existing indexer PostgreSQL (blocks + block_parents)
  -> existing Go API readiness + bounded read-only graph projection
  -> shared process snapshot cache (one refresh per interval)
  -> GET /api/landing-dag (fixed same-origin reverse proxy path)
  -> browser adapter / validated snapshot
  -> one React controller (poll, abort, freshness)
  -> pure layout -> one SVG renderer -> compact OR expanded
```

**Server:** reuse /ready logic extracted once as a function; enable route only for explicit controlled DevNet profile/configuration. Existing expected genesis is authoritative; verify /ready before and after query, compare the identity. One SQL read-only statement/transaction for bounded recent blocks (64, DAA descending, hash tie-break) and actual level-zero parent relationships; never flatten higher levels into direct edges, never expose wallet/tx/miner details. Selected-parent hints only if available, omit selected-chain colors. Return decimal uint64 values as strings. Check direct parent rows exist for non-genesis (fail closed for incomplete projection). Source data may have historical limitations; do not infer completeness. Existing count query, sampled no more than once per 30s; count observation timestamp separate from graph observation. Shared per-process refresh at most once per 3s; cache failures for interval too. Bounded query timeout, no unbounded work per client, no background worker/fanout, no new DB/queue/cache dependency. Serve unavailable (503) on failure, cache-control no-store. Read-only route, fixed limits, no arbitrary client parameters. Existing rate-limit middleware; same-origin proxy only route, TLS and rate limits before deployment, no direct RPC/management endpoints.

**Contract:** `{network:"qaspa-devnet",genesis:<64hex>,observedAt:<ISO UTC>,indexedBlocks:<decimal>,countObservedAt:<ISO UTC>,blocks:[{hash,daaScore,timestampMs,parents:[<64hex>]}]}`. Snapshot all-or-nothing; cap blocks 64, direct parents 64 each; strings and JSON size bounded. Parent outside window omitted from drawing, listed in details. No invented edges. Stable deterministic DAA groups/hash ordering, KGI zigzag center. No merging partial deltas or separate client caches: every valid response fully replaces current snapshot; old responses cannot win after disposal/visibility change. Same-genesis reset does not merge windows; clear selection/camera on missing selected hash or genesis change. Source adapter validates contract (including duplicates, parent list, timestamps) before publication.

**Client:** `features/live-dag/domain` model/layout pure; `application` one polling hook with injected source, non-overlapping requests, AbortController, deadline, visibility pause and immediate resume; `infrastructure` fixed same-origin HTTP adapter; `interface` graph SVG, panel/modal and styles. Only composition imports concrete source. Existing marketing HomePage mounts one panel. One graph component prop for interactive mode; viewport controls presentation only. No framework, global store, message bus, new npm packages or artificial interfaces beyond source port.

## 4. Implementation sequence and estimate

1. Finalize baseline #89 separately, verify current master, preserve other agents' branches. Plan first in #97.
2. Add bounded projection and cache to existing Go API, extract readiness once; use existing DB schema. Do not change service launcher/deployment by default. (~200–330 substantive LOC)
3. Port existing layout math, shared SVG and snapshot/visibility controller; compact/expanded and counters. (~300–500 LOC)
4. Add source validation/layout/cache tests and browser acceptance on built landing through same-origin test fixture route. (~200–350 LOC)
5. Real DB/API and actual mined-chain E2E through existing Services live-chain harness if available; check parent hashes independently at node/index, count and new block appearance. No claim of deployed DevNet until verified on the installed host. Document operator handoff with explicit config, private route, TLS, fallback/rollback. (~80–160 LOC)
Estimate 780–1340 substantive LOC incl tests; complexity 6/10, target reliability 9/10, confidence 8/10 on architecture, lower for installed-host qualification until evidence. Do not add implementation solely to meet estimate.

## 5. Review and acceptance matrix

| Layer | Positive | Negative |
|---|---|---|
| Projection | real direct parents, parallel DAA groups, count matches SQL, precision | incomplete parents, wrong genesis, stale index, reset, limit, cache on failure |
| Layout | deterministic per hash/DAA, all and only visible true edges, compact and expanded identical | missing outside parent, empty snapshot, multiple parents, large scores, no overflow |
| Browser | actual static production build, initial snapshot, new block/counter, zoom/pan/select/reset, desktop/mobile, dark/light, keyboard, touch and Escape | source 503/timeout, invalid JSON, hidden tab, resume, no duplicate poller, reduced motion |
| Release | existing landing QA unchanged, source attribution, all current checks, screenshots | no public node RPC, no broad proxy, no fake status, no hidden video/deployment changes |
| Real DevNet | independent actual node/index observation → API → graph hashes and edges, new mined block and counter, outage/recovery | if host/CI live chain unavailable, mark NOT RUN; fixture browser E2E is not real network qualification |

Review passes: (1) scope/dependency and ownership; (2) source truth and parent/count semantics; (3) lifecycle, stale/abort, responsive/a11y; (4) exact diff and real test results. No fabricated independent approval. Merge after applicable checks and review; don't bypass required checks. Reconcile #55 service work if touching shared files; preserve other changes and use lease. No production deployment implied.

## 6. Operational handoff

On pilot service host, enable only when configured expected DevNet genesis and address profile match; map landing HTTPS origin's exact `/api/landing-dag` to that read-only endpoint via existing authorized private connectivity. Configure request timeout/limits, no wildcard proxy or new public listener, confirm actual deployed source revision and /ready. If route missing or source unavailable, landing works and panel reports unavailable, never fake live. Rollback remove proxy or disable feature, no DB mutation. Verify origin reachability, independent source hashes and outage/recovery before publishing live claim. This PR does not grant host access.

## Historical initial plan

The prior plan is retained in the PR's first commit. It established the same source/renderer separation and verified pilot context as of 13 December; its implementation choices are superseded by the above.
