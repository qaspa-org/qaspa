/**
 * Browser view of a real PQ chain, run by services/e2e-tests/live-chain/run.sh (RUN_BROWSER=1).
 * Skipped unless LIVE_PAYOUT_ADDRESS is set; a skip is not a pass.
 */
import { formatSompi, parseSompi } from "../../app/utils/sompi";
import { expect, type Page, type Route, test } from "@playwright/test";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";

const address = process.env.LIVE_PAYOUT_ADDRESS ?? "";
const qualification = process.env.LIVE_PROFILE === "pq-testnet-3";
const networkLabel = qualification ? "Testnet" : "Devnet";
const suite = qualification ? "ML-DSA-87" : "ML-DSA-44";
const apiBase = process.env.LIVE_API_URL ?? "";
const wrongChainBase = process.env.LIVE_WRONG_CHAIN_BASE_URL ?? "";

test.skip(!address || !apiBase, "LIVE_PAYOUT_ADDRESS / LIVE_API_URL not set");

// failed requests and console errors are printed, so a stuck page says why
test.beforeEach(({ page }) => {
  page.on("requestfailed", (r) => console.log(`requestfailed ${r.url()} ${r.failure()?.errorText}`));
  page.on("response", (r) => r.status() >= 400 && console.log(`http ${r.status()} ${r.url()}`));
  page.on("console", (m) => m.type() === "error" && console.log(`console ${m.text()}`));
});

// Full-page screenshots for the visual review (integrated.sh sets LIVE_SHOTS_DIR): desktop and 390px mobile, light and
// dark. Each view is reloaded in each mode and waits for `ready` before the shot.
const shotsDir = process.env.LIVE_SHOTS_DIR;
const shoot = async (page: Page, name: string, ready: string) => {
  if (!shotsDir) return;
  mkdirSync(shotsDir, { recursive: true });
  const url = page.url();
  for (const theme of ["light", "dark"]) {
    for (const [device, width, height] of [
      ["desktop", 1440, 900],
      ["mobile", 390, 844],
    ] as const) {
      await page.setViewportSize({ width, height });
      await page.evaluate((t) => localStorage.setItem("theme", t), theme);
      await page.goto(url);
      await expect(page.getByTestId(ready).first()).toBeVisible({ timeout: 30_000 });
      // Live REST/Socket.IO intentionally never becomes idle. Wait for semantic UI readiness and fonts instead.
      await page.evaluate(() => document.fonts.ready.then(()=>undefined));
      await page.evaluate(() => new Promise<void>(resolve => requestAnimationFrame(()=>requestAnimationFrame(()=>resolve()))));
      await page.screenshot({
        path: `${shotsDir}/${process.env.LIVE_PHASE ?? "live"}-${name}-${device}-${theme}.png`,
        fullPage: true, animations: "disabled", timeout: 15_000,
      });
    }
  }
  await page.evaluate(() => localStorage.removeItem("theme"));
  await page.setViewportSize({ width: 1280, height: 720 });
  await page.goto(url);
};

// In the integration harness the miner is held until a live browser has established its baseline.
const startLiveMining = () => {
  if (process.env.LIVE_START_MINING) writeFileSync(process.env.LIVE_START_MINING, "ready\n");
};

const apiBalance = async (request: import("@playwright/test").APIRequestContext) => {
  const r = await request.get(`${apiBase}/addresses/${address}/balance`);
  expect(r.status()).toBe(200);
  return formatSompi(parseSompi((await r.json()).balance), { group: true, minDecimals: 2 });
};

test("address page shows the indexed balance exactly and no index warning", async ({ page, request }) => {
  const expected = await apiBalance(request);
  await page.goto(`/addresses/${address}`);
  await expect(page.getByTestId("balance")).toHaveText(expected);
  await expect(page.getByTestId("index-status")).toHaveCount(0);
  await expect(page.getByTestId("balance-state")).toHaveCount(0);
});

// Compare the newest row with a fresh API reading at a verified checkpoint.
const newestPaid = async (request: import("@playwright/test").APIRequestContext) => {
  const r = await request.get(`${apiBase}/addresses/${address}/full-transactions?limit=1`);
  const t = (await r.json()).transactions[0];
  return formatSompi(parseSompi(t.received) - parseSompi(t.spent), { group: true, minDecimals: 2, signed: true });
};

test("history rows show what each accepted transaction paid, and an uppercase address is the same address", async ({
  page,
  request,
}) => {
  for (const shown of [address, address.toUpperCase()]) {
    await page.goto(`/addresses/${shown}`);
    await expect(async () => {
      const paid = await newestPaid(request);
      expect(paid).not.toMatch(/^[+-]?0\.00$/);
      expect(await page.getByTestId("tx-amount").first().textContent()).toBe(paid);
      expect(await page.getByTestId("balance").textContent()).toBe(await apiBalance(request));
    }).toPass({ timeout: 30_000 });
  }
});

test("socket block hints refresh the balance without a reload", async ({ page, request }) => {
  test.setTimeout(180_000);
  await page.goto(`/addresses/${address}`);
  const before = await apiBalance(request);
  await expect(page.getByTestId("balance")).toHaveText(before);
  await page.evaluate(() => ((window as unknown as { __noReload: number }).__noReload = 1));

  startLiveMining();
  // The runner resumes mining now; the page must follow the indexed balance from socket hints alone
  await expect(page.getByTestId("balance")).not.toHaveText(before, { timeout: 150_000 });
  await expect(async () => {
    expect(await page.getByTestId("balance").textContent()).toBe(await apiBalance(request));
  }).toPass({ timeout: 30_000 });
  expect(await page.evaluate(() => (window as unknown as { __noReload?: number }).__noReload)).toBe(1);
});

test("missed real socket hints recover from the authoritative API without reloading", async ({ page, request }) => {
  test.setTimeout(180_000);
  let drop = true;
  let dropped = 0;
  await page.routeWebSocket("**/ws/socket.io/**", (socket) => {
    const server = socket.connectToServer();
    server.onMessage((message) => {
      if (drop && typeof message === "string" && message.includes('"new-block"')) {
        dropped += 1;
        return;
      }
      socket.send(message);
    });
  });
  await page.goto(`/addresses/${address}`);
  await expect(page.getByTestId("balance")).toBeVisible();
  const before = await page.getByTestId("balance").textContent();
  await page.evaluate(() => ((window as unknown as { __noReload: number }).__noReload = 1));
  startLiveMining();
  await expect.poll(() => dropped, { timeout: 60_000 }).toBeGreaterThan(0);
  await expect.poll(() => apiBalance(request), { timeout: 60_000 }).not.toBe(before);
  drop = false;
  await expect(async () => {
    expect(await page.getByTestId("balance").textContent()).toBe(await apiBalance(request));
  }).toPass({ timeout: 30_000 });
  expect(await page.evaluate(() => (window as unknown as { __noReload?: number }).__noReload)).toBe(1);
});

test("an explicit reload after missed socket hints shows the authoritative REST balance", async ({ page, request }) => {
  test.setTimeout(180_000);
  // every block hint is dropped, before and after the reload
  let dropped = 0;
  await page.routeWebSocket("**/ws/socket.io/**", (socket) => {
    const server = socket.connectToServer();
    server.onMessage((message) => {
      if (typeof message === "string" && message.includes('"new-block"')) {
        dropped += 1;
        return;
      }
      socket.send(message);
    });
  });
  // The page's own balance requests: those of the loaded page pass until it shows a balance (a first request still in
  // flight when /ready reports its cursor is cancelled and sent again, see createIndexRefresher.onCursor); every later
  // one of that page (the socket's connect hint, any coalesced or cursor refresh) is held unanswered, so only the
  // reload can update the page. The independent API observer (`request`) is not routed. Answers are recorded per
  // document: 0 = loaded, 1 = reloaded.
  const balancePath = `/addresses/${address}/balance`;
  let documentIndex = 0;
  let holding = false;
  const held: Route[] = [];
  const answers: string[][] = [[], []];
  await page.route(
    (url) => url.pathname.endsWith(balancePath),
    async (route) => {
      if (route.request().method() === "GET" && documentIndex === 0) {
        if (holding) {
          held.push(route);
          return;
        }
      }
      await route.continue();
    },
  );
  page.on("response", async (r) => {
    if (r.request().method() !== "GET" || !new URL(r.url()).pathname.endsWith(balancePath)) return;
    const into = answers[documentIndex];
    if (r.status() !== 200) into.push(`http ${r.status()}`);
    else into.push(formatSompi(parseSompi((await r.json()).balance), { group: true, minDecimals: 2 }));
  });
  await page.goto(`/addresses/${address}`);
  await expect(page.getByTestId("balance")).toBeVisible({ timeout: 30_000 });
  holding = true;
  // nothing is mined yet: every answer the loaded page got (or still gets for a request sent before this) is the
  // balance it shows
  await expect.poll(() => answers[0].length, { timeout: 30_000 }).toBeGreaterThan(0);
  const before = (await page.getByTestId("balance").textContent()) ?? "";
  expect(answers[0].every((a) => a === before)).toBe(true);
  await page.evaluate(() => ((window as unknown as { __noReload: number }).__noReload = 1));
  startLiveMining();
  await expect.poll(() => dropped, { timeout: 60_000 }).toBeGreaterThan(0);
  await expect.poll(() => apiBalance(request), { timeout: 60_000 }).not.toBe(before);
  // the hints were missed and the page's later requests are held: it shows exactly its original REST answer
  await expect(page.getByTestId("balance")).toHaveText(before);
  expect(answers[0].every((a) => a === before)).toBe(true);

  // Allow the reload: the loaded page sends nothing more meanwhile (its hints are dropped, its pending requests held).
  documentIndex = 1;
  await page.reload();
  expect(await page.evaluate(() => (window as unknown as { __noReload?: number }).__noReload)).toBeUndefined();
  await Promise.all(held.splice(0).map((r) => r.abort().catch(() => undefined))); // the unloaded page's requests
  await expect.poll(() => answers[1].length, { timeout: 30_000 }).toBeGreaterThan(0);
  // the page shows exactly what the reloaded page's own REST request answered, not the stale value
  await expect(async () => {
    expect(answers[1].every((a) => !a.startsWith("http "))).toBe(true);
    const shown = (await page.getByTestId("balance").textContent()) ?? "";
    expect(shown).not.toBe(before);
    expect(shown).toBe(answers[1][answers[1].length - 1]);
  }).toPass({ timeout: 30_000 });
  expect(answers[0].every((a) => a === before)).toBe(true);
});

// The Dashboard's indexed supply is an indexed REST view: it follows real accepted rewards from socket hints alone.
test("dashboard indexed supply follows real rewards from socket hints without a reload", async ({ page, request }) => {
  test.setTimeout(240_000);
  const apiSupply = async () => {
    const r = await request.get(`${apiBase}/info/coinsupply`);
    expect(r.status()).toBe(200);
    return formatSompi(parseSompi((await r.json()).circulatingSompi), { group: true, minDecimals: 2 });
  };
  const shown = () => page.getByTestId("indexed-supply").textContent({ timeout: 1_000 });
  type Header = { hash:string; parents:string[] };
  const indexedHeaders = new Map<string,Header>();
  const socketHeaders = new Map<string,Header>();
  page.on("websocket", ws => {
    if (!ws.url().includes("/ws/socket.io")) return;
    ws.on("framereceived", ({payload}) => {
      if (typeof payload !== "string" || !payload.startsWith('42["new-block",')) return;
      const [, event] = JSON.parse(payload.slice(2));
      if (event.dag && event.dag.hash === event.block_hash) {
        socketHeaders.set(event.dag.hash,event.dag);
        if (socketHeaders.size > 512) socketHeaders.delete(socketHeaders.keys().next().value!);
      }
    });
  });
  page.on("response", async (response) => {
    if (response.ok() && new URL(response.url()).pathname.endsWith("/api/landing-dag")) {
      const snapshot = await response.json().catch(()=>null);
      if (Array.isArray(snapshot?.blocks)) {
        for(const block of snapshot.blocks as Header[]) indexedHeaders.set(block.hash,block);
        while(indexedHeaders.size>1024)indexedHeaders.delete(indexedHeaders.keys().next().value!);
      }
    }
  });
  // A fresh document must retain indexed transaction access even if the
  // node-gated DAG endpoint cannot serve its first snapshot.
  const unavailableDag = (route: Route) => route.fulfill({status:503,contentType:"application/json",body:JSON.stringify({status:"unavailable"})});
  const fallbackResponse = page.waitForResponse(response =>
    response.ok() && new URL(response.url()).pathname.endsWith("/transactions/search"), {timeout:60_000});
  await page.route("**/api/landing-dag", unavailableDag);
  try {
    await page.goto("/");
    const response = await fallbackResponse;
    const indexedIds = new Set((await response.json() as Array<{transaction_id:string}>).map(tx=>tx.transaction_id));
    expect(indexedIds.size).toBeGreaterThan(0);
    const history = page.getByTestId("latest-transactions");
    await expect(history.locator("tbody tr").first()).toBeVisible({timeout:60_000});
    expect(indexedIds.has((await history.locator("tbody tr").first().getAttribute("data-transaction-id"))!)).toBe(true);
    await expect(history.getByTestId("latest-transactions-state")).toHaveText("Indexed history · graph unavailable");
  } finally {
    await page.unroute("**/api/landing-dag", unavailableDag);
  }
  const preview = page.locator("#explorer-live-dag");
  await preview.scrollIntoViewIfNeeded();
  const graph = preview.locator('canvas[data-engine="kaspa-graph-inspector"][data-rendered-graph]');
  await expect(graph).toBeVisible({timeout:60_000});
  await expect(async () => {
    const rendered = JSON.parse((await graph.getAttribute("data-rendered-graph")) ?? "{}");
    const hashes=new Set<string>(rendered.hashes);
    expect(hashes.size).toBeGreaterThan(0);
    expect(hashes.size).toBeLessThanOrEqual(64);
    const edges=[...hashes].flatMap(hash=>{
      const header=indexedHeaders.get(hash)??socketHeaders.get(hash);
      expect(header,hash).toBeDefined();
      return header!.parents.filter(parent=>hashes.has(parent)).map(parent=>parent+":"+hash);
    }).sort();
    expect(rendered.edges).toEqual(edges);
  }).toPass({timeout:30_000});
  const initialHashes: string[] = JSON.parse((await graph.getAttribute("data-rendered-graph"))!).hashes;
  const fullPage = page.waitForEvent("popup");
  await preview.getByRole("link",{name:"Explore BlockDAG"}).click();
  const full = await fullPage;
  await expect(full).toHaveURL(/\/dag\/?$/);
  await expect(full.locator('canvas[data-engine="kaspa-graph-inspector"][data-rendered-graph]')).toBeVisible({timeout:60_000});
  await expect(full.getByRole("dialog")).toHaveCount(0);
  await expect(full.locator(".qaspa-dag__metrics")).toHaveCount(0);
  const inspect = full.getByLabel("Inspect block");
  await full.getByLabel("Choose a block").click();
  const options = inspect.locator("option");
  await expect.poll(() => options.count()).toBeGreaterThan(1);
  const selectedHash = (await options.nth(1).getAttribute("value"))!;
  await inspect.selectOption(selectedHash);
  const details = full.getByTestId("dag-details");
  const blockLink = details.getByRole("link", {name:selectedHash, exact:true});
  await expect(blockLink).toHaveAttribute("href", `/blocks/${selectedHash}`);
  const links = details.getByRole("link");
  for (const link of await links.all()) {
    const hash = await link.textContent();
    expect(hash).toMatch(/^[a-f0-9]{64}$/);
    await expect(link).toHaveAttribute("href", `/blocks/${hash}`);
  }
  const canvas=await full.locator('canvas[data-engine="kaspa-graph-inspector"]').boundingBox();
  const viewport=full.viewportSize();
  expect(canvas&&viewport&&canvas.height>=viewport.height*.95).toBeTruthy();
  await full.close();
  let before = "";
  await expect(async () => {
    before = (await shown()) ?? "";
    expect(before).toBe(await apiSupply());
  }).toPass({ timeout: 60_000 });
  const feed = page.getByTestId("latest-transactions").locator("tbody tr");
  await expect(feed.first()).toBeVisible({ timeout: 30_000 });
  // Layout-only boundary fixture: never replace or reinterpret real chain amounts.
  expect(await page.getByTestId("latest-transactions").evaluate(section => {
    const fixture = section.cloneNode(true) as HTMLElement;
    Object.assign(fixture.style, {position:"absolute", width:"38rem", maxWidth:"none", visibility:"hidden"});
    section.parentElement!.appendChild(fixture);
    try {
      const amount = fixture.querySelector<HTMLTableCellElement>("td.qaspa-live-txs__amount")!;
      amount.textContent = "184,467,440,737.09551615 QASPA";
      const range = document.createRange();
      range.selectNodeContents(amount);
      const bounds = amount.getBoundingClientRect();
      const rects = Array.from(range.getClientRects());
      return rects.length > 0 && rects.every(rect =>
        rect.left >= bounds.left - 1 && rect.right <= bounds.right + 1);
    } finally {
      fixture.remove();
    }
  })).toBe(true);
  // A popup can suspend the preview's stream. If REST is frozen before it catches up, a missing
  // parent starts a separate local-height group offscreen. Wait for a real handoff in this document.
  const expectSocketHeader = async (baseline?: Set<string>) => {
    const phase = baseline ? "REST held" : "indexed handoff";
    await expect(async () => {
      const { hashes, edges, visible } = await graph.evaluate(canvas => ({
        ...JSON.parse(canvas.getAttribute("data-rendered-graph")!),
        visible: JSON.parse(canvas.getAttribute("data-visible-blocks") ?? "[]"),
      })) as { hashes: string[]; edges: string[]; visible: Array<{hash: string}> };
      const anchor = baseline ?? indexedHeaders;
      const fresh = [...socketHeaders.values()].filter(header => !baseline?.has(header.hash));
      const linked = fresh.filter(header => header.parents.some(parent => anchor.has(parent)));
      const rendered = fresh.filter(header => hashes.includes(header.hash));
      const onscreen = rendered.filter(header => visible.some(block => block.hash === header.hash));
      // The join edge itself can be outside the viewport. Follow only rendered edges that the
      // actual Socket.IO headers name, including when child and parent arrived out of order.
      const connected = new Set<string>();
      for (let pass = 0; pass < rendered.length; pass++) {
        const previous = connected.size;
        for (const { hash, parents } of rendered) {
          if (parents.some(parent => (anchor.has(parent) || connected.has(parent)) && edges.includes(parent + ":" + hash))) {
            connected.add(hash);
          }
        }
        if (connected.size === previous) break;
      }
      const handoff = onscreen.some(header => connected.has(header.hash));
      const details = { phase, anchor: anchor.size, received: socketHeaders.size, fresh: fresh.length,
        linked: linked.length, rendered: rendered.length, visible: onscreen.length, connected: connected.size, handoff };
      expect(baseline ? onscreen.length > 0 : handoff, JSON.stringify(details)).toBe(true);
    }).toPass({ timeout: baseline ? 30_000 : 60_000 });
  };
  await preview.scrollIntoViewIfNeeded();
  socketHeaders.clear();
  startLiveMining();
  await expectSocketHeader();
  await expect(page.getByTestId("indexed-supply-state")).toHaveAttribute("data-state", "current");
  // Live socket transactions may legitimately replace the first row while
  // REST is delayed. Watch the whole feed for an empty flash instead.
  await page.evaluate(() => {
    const feed = document.querySelector('[data-testid="latest-transactions"]')!;
    const state = window as unknown as { __emptyFeedChanges: number; __feedObserver: MutationObserver };
    state.__emptyFeedChanges = 0;
    state.__feedObserver = new MutationObserver(() => {
      if (!feed.querySelector("tbody tr")) state.__emptyFeedChanges++;
    });
    state.__feedObserver.observe(feed, { childList: true, subtree: true });
  });
  let first: string | null = null;
  // Hold replacement requests, not the first successful result. The old rows and amount must remain visible.
  let release!: () => void;
  const gate = new Promise<void>((resolve) => { release = resolve; });
  let heldSupply = 0;
  let heldFeed = 0;
  const hold = async (route: Route) => {
    if (new URL(route.request().url()).pathname.endsWith("/info/coinsupply")) heldSupply++;
    else heldFeed++;
    await gate;
    await route.continue().catch(() => undefined); // checkpoint cancellation may have discarded this request
  };
  await page.route("**/info/coinsupply", hold);
  await page.route("**/api/landing-dag", hold);
  try {
    // Take the exact baseline once interception is installed.
    first = await feed.first().getByRole("link").getAttribute("href");
    expect(first).toBeTruthy();
    before = (await shown()) ?? "";
    expect(before).not.toBe("");
    await page.evaluate(() => ((window as unknown as { __noReload: number }).__noReload = 1));
    await expect.poll(() => heldSupply, { timeout: 60_000 }).toBeGreaterThan(0);
    await expect.poll(() => heldFeed, { timeout: 60_000 }).toBeGreaterThan(0);
    await preview.scrollIntoViewIfNeeded();
    const heldBaseline = new Set<string>(JSON.parse((await graph.getAttribute("data-rendered-graph"))!).hashes);
    socketHeaders.clear();
    await expectSocketHeader(heldBaseline); // another genuine node header, first seen after both REST holds
    await expect(feed.first()).toBeVisible();
    expect(await page.evaluate(() => (window as unknown as { __emptyFeedChanges: number }).__emptyFeedChanges)).toBe(0);
    await expect(page.getByTestId("indexed-supply")).toHaveText(before);
    await expect(page.getByTestId("indexed-supply-state")).toHaveAttribute("data-state", "retained", { timeout: 60_000 });
    await expect(page.getByTestId("indexed-supply")).toHaveText(before);
  } finally {
    release();
    await page.unroute("**/info/coinsupply", hold);
    await page.unroute("**/api/landing-dag", hold);
  }
  await expect.poll(() => feed.first().getByRole("link").getAttribute("href"), { timeout: 120_000 }).not.toBe(first);
  await preview.scrollIntoViewIfNeeded();
  await expect(async()=>{
    const next = JSON.parse((await graph.getAttribute("data-rendered-graph")) ?? "{}");
    expect(next.hashes.some((h:string)=>!initialHashes.includes(h))).toBe(true);
  }).toPass({timeout:120_000});
  await expect(async () => {
    const now = await shown();
    expect(now).not.toBe(before);
    expect(now).toBe(await apiSupply());
  }).toPass({ timeout: 150_000 });
  await expect(page.getByTestId("indexed-supply-state")).toHaveAttribute("data-state", "current");
  await expect(page.getByTestId("index-status")).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { __noReload?: number }).__noReload)).toBe(1);
});

test("an explorer whose API expects another chain says so and does not verify the balance", async ({ page }) => {
  test.skip(!wrongChainBase, "no wrong-chain explorer");
  await page.goto(`${wrongChainBase}/addresses/${address}`);
  await expect(page.getByTestId("index-status")).toHaveAttribute("data-state", "wrong_chain", { timeout: 30_000 });
  await expect(page.getByTestId("balance-state")).toContainText("Not verified");
});

// integrated.sh: LIVE_EXPECT_INDEX_STATE while the indexer's only endpoint is a same-chain node behind the cursor.
test("index state while the only source is lagging: the page names it and does not verify the balance", async ({
  page,
}) => {
  const expected = process.env.LIVE_EXPECT_INDEX_STATE;
  test.skip(!expected, "no integrated lagging-source checkpoint");
  test.setTimeout(180_000); // 8 real screenshots plus reloads; retain all state assertions
  await page.goto(`/addresses/${address}`);
  await expect(page.getByTestId("index-status")).toHaveAttribute("data-state", expected!, { timeout: 30_000 });
  await expect(page.getByTestId("balance-state")).toContainText("Not verified");
  await expect(page.getByText(/^Verified zero/)).toHaveCount(0);
  await expect(page.getByTestId("network")).toHaveText(networkLabel);
  await shoot(page, "address-lagging", "balance");
  await page.goto("/");
  await expect(page.getByTestId("index-status")).toHaveAttribute("data-state", expected!, { timeout: 30_000 });
  await expect(page.getByTestId("index-status")).toContainText("does not have complete acceptance history");
  await shoot(page, "dashboard-lagging", "index-status");
});

// run.sh outage phase: LIVE_OUTAGE_DIR is a control directory. The test writes `<step>.request`; the runner performs
// the step (node stop/start with its miners, API stop/start, socket server restart) and answers `<step>.done`. Mining
// pays another address, so the watched balance is stable and every check is exact; blocks still flow at the runner's
// pacing. One page stays open throughout: it must show each outage and recover from it by itself.
test("node, API and socket restarts under an open page recover without a reload", async ({ page, request }) => {
  const control = process.env.LIVE_OUTAGE_DIR;
  test.skip(!control, "no outage control directory");
  test.setTimeout(900_000);
  const step = async (name: string) => {
    writeFileSync(`${control}/${name}.request`, "");
    await expect.poll(() => existsSync(`${control}/${name}.done`), { timeout: 300_000, intervals: [500] }).toBe(true);
  };
  const shot = async (name: string) => {
    const dir = process.env.LIVE_OUTAGE_SHOTS_DIR;
    if (!dir) return;
    mkdirSync(dir, { recursive: true });
    await page.screenshot({ path: `${dir}/${name}.png`, fullPage: true });
  };
  // the page's own Socket.IO traffic: connections opened and new-block events received
  const ws = { opened: 0, blocks: 0 };
  page.on("websocket", (socket) => {
    if (!socket.url().includes("/ws/socket.io")) return;
    ws.opened += 1;
    socket.on("framereceived", (f) => {
      if (typeof f.payload === "string" && f.payload.includes('"new-block"')) ws.blocks += 1;
    });
  });
  // the page's own balance refetches (socket hints, reconnects, recovery)
  let balanceFetches = 0;
  page.on("request", (r) => {
    if (r.method() === "GET" && new URL(r.url()).pathname.endsWith(`/addresses/${address}/balance`)) balanceFetches++;
  });
  const status = page.getByTestId("index-status");
  const ready = async (timeout: number) => {
    await expect(status).toHaveCount(0, { timeout });
    await expect(async () => {
      expect(await page.getByTestId("balance").textContent()).toBe(await apiBalance(request));
    }).toPass({ timeout: 60_000 });
  };
  // events flow on the page's socket and trigger refetches of the indexed views
  const following = async (what: string) => {
    const blocks = ws.blocks;
    const fetches = balanceFetches;
    await expect
      .poll(() => ws.blocks, { timeout: 120_000, message: `${what}: new-block events` })
      .toBeGreaterThan(blocks + 5);
    await expect
      .poll(() => balanceFetches, { timeout: 60_000, message: `${what}: refetches` })
      .toBeGreaterThan(fetches);
  };

  await page.goto(`/addresses/${address}`);
  await ready(60_000);
  await page.evaluate(() => ((window as unknown as { __noReload: number }).__noReload = 1));
  await following("before the outages");
  await shot("1-before");

  // The node stops (its miners too): the API's /ready is not_ready, the page says so; the socket stays connected.
  await step("node-stop");
  await expect(status).toBeVisible({ timeout: 60_000 });
  // the real status: the node is unreachable and indexing paused, not "incomplete history"
  await expect(status).toHaveAttribute("data-state", "node_unavailable", { timeout: 60_000 });
  await expect(status).toHaveText(/^Node unavailable — indexing is paused\. Showing data indexed up to DAA \d+;/);
  await shot(`2-node-down-${await status.getAttribute("data-state")}`);
  const opened = ws.opened;
  await step("node-start");
  await ready(300_000);
  await following("after the node restart");
  expect(ws.opened).toBe(opened); // the same Socket.IO connection carried the events again
  await shot("3-node-recovered");

  // The API stops: the page says the index is unavailable, then recovers when the API is back.
  await step("api-stop");
  await expect(status).toHaveAttribute("data-state", "unavailable", { timeout: 60_000 });
  await shot("4-api-down");
  await step("api-start");
  await ready(120_000);
  await following("after the API restart");
  await shot("5-api-recovered");

  // The socket server restarts: the page reconnects, joins its room again and refetches.
  await step("socket-restart");
  await expect.poll(() => ws.opened, { timeout: 120_000 }).toBeGreaterThan(opened);
  await following("after the socket server restart");
  await ready(60_000);
  await shot("6-socket-recovered");
  expect(await page.evaluate(() => (window as unknown as { __noReload?: number }).__noReload)).toBe(1);
});

test("a malformed compact PQ address is rejected, not shown as zero", async ({ page }) => {
  const bad = address.slice(0, -1) + (address.endsWith("q") ? "p" : "q"); // checksum broken
  const response = await page.goto(`/addresses/${bad}`);
  expect(response?.status()).toBe(400);
  await expect(page.getByTestId("balance")).toHaveCount(0);
});

test("a real PQ payment: the recipient shows the exact amount and the transaction its exact fee", async ({
  page,
  request,
}) => {
  test.skip(!process.env.LIVE_MONEY && !process.env.LIVE_H4_RECEIPT, "no money phase");
  const h4 = process.env.LIVE_H4_RECEIPT ? JSON.parse(readFileSync(process.env.LIVE_H4_RECEIPT, "utf8")) : null;
  if (h4) expect(h4.label).toBe("H4");
  const pays = h4
    ? [h4.pay_with_change, h4.receive_after_backup, h4.spend_recovered]
    : readFileSync(process.env.LIVE_MONEY!, "utf8")
        .trim()
        .split("\n")
        .map((l) => JSON.parse(l));
  // Monetary verification requires a closed indexed view. The live-event phase has its own assertions.
  const ready = await request.get(`${apiBase}/ready`);
  expect(ready.status(), await ready.text()).toBe(200);
  const [pay1, last] = [pays[0], pays[pays.length - 1]]; // the last recipient received exactly one payment
  await page.goto(`/addresses/${last.to}`);
  await expect(page.getByTestId("balance")).toHaveText(
    formatSompi(BigInt(last.amount), { group: true, minDecimals: 2 }),
  );
  await expect(page.getByTestId("balance-state")).toHaveCount(0);
  await expect(page.getByTestId("tx-amount").first()).toHaveText(
    formatSompi(BigInt(last.amount), { group: true, minDecimals: 2, signed: true }),
  );
  await expect(page.getByTestId("address-kind")).toHaveText(`PQ Address · ${suite}`);
  for (const pay of h4 ? pays : [pay1]) {
    await page.goto(`/transactions/${pay.txid}`);
    await expect(page.getByTestId("tx-fee")).toHaveText(formatSompi(BigInt(pay.fee), { group: true, minDecimals: 2 }));
    // the classification the page shows for a real payment: every input and output is a compact PQ output
    await expect(page.getByTestId("tx-kind")).toHaveText("PQ Payment");
    await expect(page.getByTestId("tx-status")).toHaveText("Accepted");
    await expect(page.getByTestId("output-kind").first()).toBeVisible();
    for (const kind of await page.getByTestId("output-kind").allTextContents())
      expect(kind).toBe(`PQ Output · ${suite}`);
    expect(await page.getByTestId("output-amount").allTextContents()).toContain(
      formatSompi(BigInt(pay.amount), { group: true, minDecimals: 2 }),
    );
  }
  await page.goto(`/transactions/${pay1.txid}`);
  await expect(page.getByTestId("inputs").getByTestId("output-kind").first()).toBeVisible(); // inputs rendered
  await expect(page.getByTestId("input-amount-unknown")).toHaveCount(0);
});

// integrated.sh: LIVE_TX_STATE="<txid>=accepted|removed" at a closed checkpoint (a reorg removed or reaccepted it).
test("selected-chain state of a transaction: removed is Not accepted, reaccepted names its new block", async ({
  page,
  request,
}) => {
  test.skip(!process.env.LIVE_TX_STATE, "no integrated reorg checkpoint");
  const [txid, state] = process.env.LIVE_TX_STATE!.split("=");
  const r = await request.get(`${apiBase}/transactions/${txid}`);
  expect(r.status()).toBe(200); // a removed transaction keeps its raw observation
  const tx = await r.json();
  expect(tx.is_accepted).toBe(state === "accepted");
  await page.goto(`/transactions/${txid}`);
  await expect(page.getByTestId("tx-kind")).toHaveText("PQ Payment");
  if (state === "accepted") {
    await expect(page.getByTestId("tx-status")).toHaveText("Accepted");
    await expect(page.getByText("Transaction is not accepted.", { exact: true })).toHaveCount(0);
    await expect(page.getByText(tx.accepting_block_hash).first()).toBeVisible();
  } else {
    await expect(page.getByTestId("tx-status")).toHaveText("Not accepted");
    await expect(page.getByText("Transaction is not accepted.", { exact: true })).toBeVisible();
    // a removed transaction's outputs are not called spent or unspent
    await expect(page.getByTestId("output-spent")).toHaveCount(0);
  }
  await shoot(page, "tx-reorg", "tx-status");
});

// The views a first-time visitor sees, with the tags and exact amounts of real chain data; shots for the visual review.
test("visual tour: dashboard, block, PQ payment, mining rewards and addresses show the real classification", async ({
  page,
  request,
}) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.getByTestId("network")).toHaveText(networkLabel);
  await expect(page.getByRole("link", { name: "Qaspa Explorer home" })).toBeVisible();
  await expect(page.getByTestId("indexed-supply-state")).toHaveAttribute("data-state", "current", { timeout: 30_000 });
  await expect(page.getByTestId("index-status")).toHaveCount(0);
  await expect(page.getByText(/Kaspa|\bKAS\b|\$\d/)).toHaveCount(0);
  await shoot(page, "dashboard", "network");

  // mining rewards to the payout address: the newest and the oldest, with the maturity the node rule gives
  type Utxo = {
    outpoint: { transactionId: string };
    utxoEntry: { blockDaaScore: number; isCoinbase: boolean; amount: string };
  };
  const utxos: Utxo[] = [];
  // Qualification reaches maturity after 1,000 DAA. The oldest reward can be well beyond page one.
  for (;;) {
    const response = await request.get(`${apiBase}/addresses/${address}/utxos?limit=500&offset=${utxos.length}`);
    expect(response.ok()).toBe(true);
    const batch: { utxos: Utxo[]; total: number } = await response.json();
    utxos.push(...batch.utxos);
    if (utxos.length === batch.total) break;
    expect(batch.utxos.length).toBeGreaterThan(0);
    expect(utxos.length).toBeLessThan(batch.total);
  }
  const rewards = utxos
    .filter((u) => u.utxoEntry.isCoinbase)
    .sort((a, b) => a.utxoEntry.blockDaaScore - b.utxoEntry.blockDaaScore);
  expect(rewards.length).toBeGreaterThan(0);
  const maturityDaa = qualification ? 1000 : 10;
  const picks = [...new Set([rewards[rewards.length - 1], rewards[0]])];
  for (const [i, reward] of picks.entries()) {
    const now = (await (await request.get(`${apiBase}/ready`)).json()).coverage.node_virtual_daa_score;
    // the node's rule, as integrated.sh checks it against the wallet: immature while daa + maturity > virtual
    const expected = reward.utxoEntry.blockDaaScore + maturityDaa > now ? "Immature" : "Mature";
    await page.goto(`/transactions/${reward.outpoint.transactionId}`);
    await expect(page.getByTestId("tx-kind")).toHaveText("Mining Reward");
    await expect(page.getByTestId("tx-status")).toHaveText("Accepted");
    const payload = await (await request.get(`${apiBase}/transactions/${reward.outpoint.transactionId}`)).json();
    expect(payload.payload_available).toBe(true);
    expect(payload.payload).toMatch(/^(?:[0-9a-f]{2})+$/);
    await expect(page.getByTestId("transaction-payload")).toHaveText(
      `${payload.payload.length / 2} bytes · ${payload.payload.length > 64 ? payload.payload.slice(0, 64) + "…" : payload.payload}`,
    );
    await expect(page.getByTestId("maturity").first()).toHaveText(expected);
    expect(await page.getByTestId("output-amount").allTextContents()).toContain(
      formatSompi(parseSompi(reward.utxoEntry.amount), { group: true, minDecimals: 2 }),
    );
    await shoot(page, `tx-reward-${i ? "oldest" : "newest"}-${expected.toLowerCase()}`, "maturity");
  }

  await page.goto(`/addresses/${address}?tab=utxos`);
  await expect(page.getByTestId("balance")).toHaveText(await apiBalance(request));
  await expect(page.getByTestId("maturity").first()).toBeVisible();
  await shoot(page, "address-payout-utxos", "maturity");
  await page.goto(`/addresses/${address}`);
  await shoot(page, "address-payout", "tx-amount");

  const pays = process.env.LIVE_MONEY
    ? readFileSync(process.env.LIVE_MONEY, "utf8")
        .trim()
        .split("\n")
        .map((l) => JSON.parse(l))
    : [];
  for (const [i, pay] of pays.entries()) {
    await page.goto(`/transactions/${pay.txid}`);
    await expect(page.getByTestId("tx-kind")).toHaveText("PQ Payment");
    await expect(page.getByTestId("output-spent").first()).toBeVisible();
    await shoot(page, `tx-pq-payment-${i + 1}`, "tx-fee");
    await page.goto(`/addresses/${pay.to}`);
    await expect(page.getByTestId("balance")).toBeVisible();
    await shoot(page, `address-recipient-${i + 1}`, "balance");
  }
  // the block that accepted the first payment (or the newest reward), with its transactions classified
  const tx = await (
    await request.get(`${apiBase}/transactions/${pays[0]?.txid ?? picks[0].outpoint.transactionId}`)
  ).json();
  await page.goto(`/blocks/${tx.accepting_block_hash}`);
  await expect(page.getByTestId("tx-kind").first()).toBeVisible();
  await shoot(page, "block", "tx-kind");
});
