# Qaspa landing — original KGI renderer and Explorer-backed live data

**Owner correction, 13 Dec 2026:** supersedes SVG/modal implementation decisions below. The owner specifically requires the original GitHub Kaspa Graph Inspector implementation, including its animated timeline, sprites and relationships. No parallel renderer, no imitation, no iframe to an external Kaspa instance, no dialog. Existing scope/DevNet honesty and source checks remain.

## Selected implementation

- Source: kaspa-live/kaspa-graph-inspector, pinned commit `85da9f7227a49a34fa856cc02acaf79cb31dec87`, ISC. Vendor its actual `TimelineContainer.ts`, `BlockSprite.ts`, `EdgeSprite.ts`, `HeightSprite.ts`, `Theme.ts` and required model/helpers/type declarations. Preserve source provenance and license; separate import from changes. Reuse original Pixi and CreateJS TweenJS runtime pinned to its lockfile (Pixi 6.5.8, CreateJS beta.4). Only adapt hosting, theme, lifetime and feed; do not recreate its geometry or animation.
- Both compact and full page mount one shared KGI host and adapter. Preview is noninteractive apart from normal link to `/dag/` (new tab, no modal). Full page uses entire viewport, standard KGI block selection, timeline motion, zoom and recenter. Retain accessible block selector/details for canvas. No external graph service, fabricated graph, replay source or original KGI API dependency.
- Reuse the existing Qaspa read-only REST contract and readiness. Existing `/blocks` summary omits parent links; `/blocks/{hash}` flattens levels; therefore retain one bounded Go API projection `/api/landing-dag` as a narrow extension of existing API, not a new indexer. Browser talks to same-origin route only. The same snapshot is passed into KGI, map stable IDs and groups, edges child→actual level-zero parent; unknown color neutral. Graph display height uses the original KGI processor rule (max visible-parent height + 1, window-relative and anchored to overlapping hashes where possible), not DAA or actual chain height. Reject visible cycles; equal-DAA parents and children must be in different columns. DAA and money values stay exact decimal strings at the API boundary. Never infer red/blue membership or finality from DAA. On theme/generation change reinitialize renderer safely. Hidden/offscreen preview stops GPU rendering; dispose timers, tween targets, textures and canvas when removed. Respect reduced motion.
- Dependency boundary: small isolated vendor npm lock closure of the original KGI lock, only Pixi/CreateJS runtime (no CRA/MUI/React duplication). Frozen landing pnpm lock stays unchanged; explicit `npm ci --prefix vendor/kgi --ignore-scripts` in install/QA and documented local setup. No unpinned network import.
- Replace SVG-specific tests with original renderer integration tests: verify actual canvas, rendered sprite/edge census from the renderer, updates and animation, compact→new tab full-page navigation, selection/zoom/theme, failures and recovery. Browser and actual isolated mined-chain tests must exercise the same implementation; don't count fixtures as live node evidence.

## Explorer contracts and Rust indexer boundary

Inspected Services #55 head `18cedd49f239087f6e728c7a1762cf973776df6f`, Rust indexer planning #95 head `deff6de2230bbb5facd86ea6733bd5d4c0e46357`. #95 explicitly retains Go API, Socket.IO, Explorer, readiness/coverage and PostgreSQL contracts; changes the writer, not public API. The landing must never call Python or Rust indexer directly, depend on its physical schema or read a DB itself. If physical storage changes, existing API owner adapts its projection and runs parity suite (including graph parents/count); no dual implementation in landing.

| Metric / activity | Existing contract | Display rule |
|---|---|---|
| Indexed blocks | /info/blockdag blockCount or graph projection indexedBlocks | Stored rows including genesis; not lifetime block production |
| Node virtual DAA / indexed cursor DAA | /ready coverage | Only if verified; no DAA→block count conversion |
| Recent blocks | /blocks, /blocks/{hash} | Hash, time, transaction count; details via Explorer |
| Latest transactions | #55 Dashboard gets latest block transactionIds then POST /transactions/search, dedup, 8 items | Reuse existing DTO; coinbase separately marked, regular payment amount not net receiver amount |
| Tx amount | outputs[].amount decimal sompi | BigInt exact sum, label “Output total” (includes change); 1 QASPA=100,000,000 sompi; acceptance distinct from observed/included |
| Hashrate | /info/hashrate available, formatted, window, last_updated | Node estimate, not physical ASIC speed |
| Indexed supply | /info/coinsupply circulatingSompi | Only when readiness and index checkpoint verify funds; not public circulating market supply |
| History | /transactions/count?days=N | Count semantics checked before claims; separate regular/coinbase |
| BPS/TPS | no proven reliable current rate in these sources | Deferred until defined measured window and verified observations |

Next small activity increment: 4–6 transaction rows (hash, time, output total, type, acceptance; prioritize regular payments when present), link to configured Explorer transaction page, latest blocks/estimated hashrate optional. Existing Dashboard pattern is source of truth; no new DB or indexer, no per-visitor N+1 to pilot. A small shared cached API activity projection may reuse existing blocks/transactions use cases if necessary, with bounded batch, explicit timestamps/readiness and exact amount strings. No fabricated transactions, mainnet claims, prices, wallets' private material, unverified coin supply or fake TPS. Do not add this broader feed until renderer replacement is qualified or owner selects the exact activity scope. Reconcile #55/#90 and #95 after their final merges; record actual tested candidate and do not declare Rust parity before implementation.

### Review priorities

1. Actual KGI file provenance and visual animation parity, no SVG replacement left.
2. Stable source adapter, genuine parent edges, no unverified monetary/consensus claims, no public node/admin API.
3. Two routes, viewport/theme/mobile, GPU lifecycle and source cleanup.
4. Frozen dependency installation, actual source build, browser screenshots and real-node qualification. Full deployment and indexer migration remain separate.

## Owner extension — live network activity on both applications (13 Dec)

**Selected scope:** four real network metrics (hashrate estimate, indexed block count, verified indexed supply, indexed BPS), Latest transactions, existing KGI preview on Explorer, separate full-page graph. No Explorer-wide redesign until the owner decides. Square theme toggle only. No Rust implementation, deployment, new database, queue, websocket gateway, fake metric or duplicated renderer.

### Dependencies and sequencing

- #89 is the independent landing baseline. Exact-head checks and open review findings must be resolved; no bypass.
- #97 owns the existing renderer and the narrowly exposed read-only projection. Exact e8158999 browser QA passed including original KGI desktop/mobile; real mined DevNet remains a separate gate. This extension changes the head, so repeat all applicable tests.
- #55 owns the new Explorer and explicit current-funds capability. Its branch is independently maintained; #99 is the narrowly stacked retention/theme regression fix, not a second Services recovery implementation. Reconcile #55/#99 before wiring shared live views; do not copy or overwrite the legacy master Dashboard.
- #95 changes the indexer implementation, not the public Go/REST boundary. Requalify projection and money contracts after that migration, using real Rust indexer parity, not a mocked promise.

### Metric semantics and UI

| Field | Source | Update / failure semantics |
|---|---|---|
| indexedBlocks | existing sampled GetBlockCount | Exact decimal string; sampled at most every 30 s, includes stored genesis; reset permitted |
| indexedBps | count delta / elapsed seconds | Approximate **indexed** throughput over two 30 s samples; only continuous same-genesis tip, nonnegative delta, bounded 30–120 s interval; no design target fallback |
| hashrateHps | existing verified node EstimateNetworkHashesPerSecond RPC, same 1000-block window as Info | Decimal string; require stable verified connection epoch across projection; optional bounded sample, no invented zero |
| indexedSupplySompi | existing CoinSupply use case | Exact decimal string; only explicit validated current_funds=indexed, same checkpoint during sample; unavailable on legacy #97 baseline; never market supply |
| observedAt / countObservedAt / metricsObservedAt | server observations | Separate timestamps, no fake live status, prior successful data retained visibly marked delayed when source fails |

The graph polls at 3 s as before; heavier metrics sample with the count. No extra visitor-driven RPC or SQL query fanout. Metric errors are optional; readiness/identity failure fails closed. Four responsive metric cards use exact text with a short CSS transition on changed values (no interpolated money/count and reduced-motion support). The animation is not a claim of intervening blocks. After #55 integration qualify actual supply availability and reorg/reset behavior; if strict checkpoint sampling cannot make progress under measured load, implement an atomic read-only amount+checkpoint projection through the existing API owner, not a relaxed verification gate.

### Shared component boundary for the remaining integration

Use one source for KGI host, projection, snapshot parsing, polling and `LatestTransactions` display; no second renderer, no iframe or embedding another chain. Both apps are React 19 but Next static export and React Router/Vite build independently. Explorer Dockerfile currently copies only its build context; a cross-directory import alone will break installed/release-bundle builds. Choose a small repository-local shared source package (no published package/version service); move actual KGI vendor/provenance and pinned runtime lock once, use explicit local install/build input in each application, update both frozen-install paths and only the affected Explorer Docker/compose/release build contexts after auditing them. Preserve existing app framework, theme owner and router: graph host accepts theme/interactive/selection inputs, adapters supply source and links; no React dependency duplicated, no Next imports in shared code. Verify standalone app builds from clean checkout and the existing installed Services bundle. Do not fork a shared component per app.

For transactions, use existing block summaries/details and bounded POST /transactions/search semantics. #99 makes its query stable by network+genesis and retains complete batches while refreshing. Extract pure normalized row model (hash, type, output-total sompi, acceptance, block time) and presentation without React Router-specific links; inject link target per app. Landing needs a bounded cached GET activity projection of these existing use cases behind the same read-only API boundary, not a per-visitor N+1 or broad proxy. Limit 6–8 rows, deduplicate IDs, distinguish coinbase from PQ payment, label output total (includes change), preserve unknown amounts/acceptance, stable row keys, keep last complete same-network batch through delay and outage. Explorer's old values remain visible with explicit refreshing/stale status; never claim current supply until the current checkpoint is verified. Network identity change clears cached views. Reuse existing exact sompi utility rather than two implementations when shared package is introduced.

### Acceptance and review gates

1. Exact source/provenance: original KGI sprites, edges, animations in landing preview, Explorer preview and full viewport route; real hash census and same snapshot, no modal, theme changes without geometry rewrite.
2. Runtime: true DevNet mining increases actual graph/count and updates feed; compare sampled hash rate with node estimator, supply with independent SQL/API and checkpoint, BPS with count/time delta. Include quiet interval (0), rollback, same-genesis reset, invalid/missing metric, wrong chain, source outage, reconnection, hidden tab and reduced motion. Missing data is not 0.
3. Browser: desktop/mobile light/dark, stable DOM rows and amount during deliberately held real HTTP responses, updated rows and exact amount on release, square non-shrinking theme button, no overflow/blank frame; capture actual screenshots.
4. Build/packaging: frozen install/build for Next and Vite, actual Explorer release image/bundle with shared package present, no outside dependency or extra public API paths; review exact HEAD, independently rerun applicable CI, then merge in dependency order. Do not count queued/skipped or historical results as fresh PASS.

Incremental estimate (excluding unchanged KGI/vendor source): metric projection and cards 300–500 LOC; shared source extraction/build wiring 200–400; transaction projection/adapters/UI 250–450; Explorer integration/regressions 150–300; additional E2E 250–450. Total 1,150–2,100 LOC; complexity 7/10, target reliability 9/10, architecture confidence 8/10 pending actual clean-build and #55 contract qualification. Do not add code merely to meet estimates.

## Previous plan (historical; conflicting renderer/modal choices superseded)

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

## Shared source implementation increment

Canonical source now lives in `services/explorer/shared/live-ui`. The landing stages this exact source through its existing frozen KGI install command; the generated directory is ignored. Explorer builds in its existing context and installs the same isolated KGI lock. No independent graph geometry or duplicate source. Shared preview, full-page controls, metric cards, transaction table, validated snapshot and bounded polling are framework-neutral. Next and React Router own their routes and link adapters. The recent transaction projection is a single bounded read-only SQL view within the graph snapshot; exact output sums, stable IDs, included-block time, and acceptance are separate. A separate atomic supply query requires the validated funds capability and the observed accepted checkpoint; a failed sample does not poison the graph. Full cross-application qualification requires #55 capability baseline and reconciliation of #97/#99; no fake funds claim on legacy master. 

## Owner correction: original fullscreen / real-time (13 Dec)

Upstream pinned web/src/App.tsx fills the viewport and overlays Sidebar.tsx at right; index.tsx default scale is 0.4; ApiDataSource ticks at 200 ms. Reuse this interaction and full-canvas structure, vertical zoom/track controls and on-demand block details; no metric cards or full-width headers in fullscreen. Landing metrics are flat and roll changed digits with exact string arithmetic and reduced-motion support. Existing Socket.IO new-block (Python node notification) is a wake hint only; shared controller starts an authoritative REST request without waiting for 3 s poll, coalesces at 200 ms, retries bounded pending hashes until indexed and falls back to 3 s reconciliation. API cache shared across visitors (200 ms graph, 5 s heavier metrics, 1 s failure backoff). No claim of rendering unindexed node headers; actual new-block visibility includes index commit latency. No second socket server or indexer change. Verify immediate wake with real WebSocket client fixture and real node Socket.IO tunnel, no overlapping requests, exact values and fullscreen canvas >=95% viewport; recheck on both applications.

## Direct node observation correction

The existing Python indexer has a 4 s synced poll plus 2 s idle poll and batches commits; accelerating REST alone cannot deliver per-block appearance. Extend the existing new-block event with optional verified DevNet header (hash, direct parents, exact DAA/time, genesis and stream session). Verify genesis/network on the same gRPC stream before subscribing; do not emit verified headers from unknown sources. Keep raw observed graph separate from indexed metrics and transaction acceptance; bound to 64 visible blocks, expire unconfirmed observations, reconcile/deduplicate against REST, clear on disconnect/source change or network reset. Test real mining while REST is deliberately unavailable, then recovery; also validate wrong genesis, duplicate events and unchanged indexed count and supply. The old/new indexer contract is untouched.
