/**
 * Browser view of a real pq-devnet-1 chain, run by services/e2e-tests/live-chain/run.sh (RUN_BROWSER=1).
 * Skipped unless LIVE_PAYOUT_ADDRESS is set; a skip is not a pass.
 */
import { formatSompi, parseSompi } from "../../app/utils/sompi";
import { expect, test } from "@playwright/test";
import { readFileSync, writeFileSync } from "node:fs";

const address = process.env.LIVE_PAYOUT_ADDRESS ?? "";
const apiBase = process.env.LIVE_API_URL ?? "";
const wrongChainBase = process.env.LIVE_WRONG_CHAIN_BASE_URL ?? "";

test.skip(!address || !apiBase, "LIVE_PAYOUT_ADDRESS / LIVE_API_URL not set");

// failed requests and console errors are printed, so a stuck page says why
test.beforeEach(({ page }) => {
  page.on("requestfailed", (r) => console.log(`requestfailed ${r.url()} ${r.failure()?.errorText}`));
  page.on("response", (r) => r.status() >= 400 && console.log(`http ${r.status()} ${r.url()}`));
  page.on("console", (m) => m.type() === "error" && console.log(`console ${m.text()}`));
});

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
      expect(await page.getByTestId("tx-amount").first().textContent()).toBe(`${paid} KAS`);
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
  // every block hint is dropped, before and after the reload: only the reload's REST requests can update the page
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
  await page.goto(`/addresses/${address}`);
  await expect(page.getByTestId("balance")).toBeVisible();
  const before = (await page.getByTestId("balance").textContent()) ?? "";
  await page.evaluate(() => ((window as unknown as { __noReload: number }).__noReload = 1));
  startLiveMining();
  await expect.poll(() => dropped, { timeout: 60_000 }).toBeGreaterThan(0);
  await expect.poll(() => apiBalance(request), { timeout: 60_000 }).not.toBe(before);
  // the hints were missed: the page still shows the old balance although the API moved on
  await expect(page.getByTestId("balance")).toHaveText(before);
  const answers: string[] = [];
  page.on("response", async (r) => {
    if (r.request().method() === "GET" && new URL(r.url()).pathname.endsWith(`/addresses/${address}/balance`)) {
      if (r.status() !== 200) answers.push(`http ${r.status()}`);
      else answers.push(formatSompi(parseSompi((await r.json()).balance), { group: true, minDecimals: 2 }));
    }
  });
  await page.reload();
  expect(await page.evaluate(() => (window as unknown as { __noReload?: number }).__noReload)).toBeUndefined();
  await expect.poll(() => answers.length, { timeout: 30_000 }).toBeGreaterThan(0);
  expect(answers.every((a) => !a.startsWith("http "))).toBe(true);
  // the page shows exactly what the reload's REST request answered, not the stale value
  await expect(async () => {
    const shown = (await page.getByTestId("balance").textContent()) ?? "";
    expect(shown).not.toBe(before);
    expect(answers).toContain(shown);
    expect(shown).toBe(answers[answers.length - 1]);
  }).toPass({ timeout: 30_000 });
  expect(dropped).toBeGreaterThan(0);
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
  await page.goto(`/addresses/${address}`);
  await expect(page.getByTestId("index-status")).toHaveAttribute("data-state", expected!, { timeout: 30_000 });
  await expect(page.getByTestId("balance-state")).toContainText("Not verified");
  await expect(page.getByText(/^Verified zero/)).toHaveCount(0);
});

test("a malformed pq-devnet-1 address is rejected, not shown as zero", async ({ page }) => {
  const bad = address.slice(0, -1) + (address.endsWith("q") ? "p" : "q"); // checksum broken
  const response = await page.goto(`/addresses/${bad}`);
  expect(response?.status()).toBe(400);
  await expect(page.getByTestId("balance")).toHaveCount(0);
});

test("a real PQ payment: the recipient shows the exact amount and the transaction its exact fee", async ({ page, request }) => {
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
    `${formatSompi(BigInt(last.amount), { group: true, minDecimals: 2, signed: true })} KAS`,
  );
  for (const pay of h4 ? pays : [pay1]) {
    await page.goto(`/transactions/${pay.txid}`);
    await expect(page.getByTestId("tx-fee")).toHaveText(formatSompi(BigInt(pay.fee)));
  }
  await page.goto(`/transactions/${pay1.txid}?tab=inputs`); // the per-input amounts live on the inputs tab
  await expect(page.getByText("Sig Op Count").first()).toBeVisible(); // the inputs table rendered, so the count below is real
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
  if (state === "accepted") {
    await expect(page.getByText("Not accepted", { exact: true })).toHaveCount(0);
    await expect(page.getByText("Transaction is not accepted.", { exact: true })).toHaveCount(0);
    await expect(page.getByText("Accepted", { exact: true })).toBeVisible();
    await expect(page.getByText(tx.accepting_block_hash).first()).toBeVisible();
  } else {
    await expect(page.getByText("Not accepted", { exact: true })).toBeVisible();
    await expect(page.getByText("Transaction is not accepted.", { exact: true })).toBeVisible();
  }
});
