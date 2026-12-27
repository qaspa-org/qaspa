import { expect, test, type Page } from "@playwright/test";

// Runs without a node or an index: every API answer and the Socket.IO feed are supplied here. The Explorer must be
// built or served with VITE_API_BASE and VITE_SOCKET_URL set to API.
const API = process.env.FIXTURE_API ?? "http://127.0.0.1:18080";
const A = "qaspa-test21qvqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqh7dmz3";
const B = "qaspa-test21qvrswpc8qurswpc8qurswpc8qurswpc8qurswpc8qurswpc8qursw9nc5xy";
const id = (n: number) => n.toString(16).padStart(64, "0");
const COIN = 100_000_000n;

interface Index {
  txs: number;
  utxos: number;
  /** an HTTP status, or "hang" to leave requests unanswered */
  lists: number | "hang";
  complete: boolean;
  /** the first block of the indexed chain, its genesis */
  start: string;
  balance: string;
  /** "down" fails every request, as during a switch of the API */
  api: "up" | "down";
}

async function serve(page: Page, initial: Partial<Index> = {}) {
  const index: Index = { txs: 0, utxos: 0, lists: 200, complete: true, start: id(7), balance: "0", api: "up", ...initial };
  const offsets: { list: string; address: string; offset: number }[] = [];
  let block = 0;
  let dropFeed = () => {};
  let sendBlock: (outputs: number, total: string | null | undefined) => void = () => {};
  await page.route(`${API}/**`, async (route) => {
    const url = new URL(route.request().url());
    const answer = (json: unknown, status = 200) =>
      route.fulfill({ status, json, headers: { "access-control-allow-origin": "*" } });
    if (index.api === "down") return route.abort();
    if (url.pathname === "/ready")
      return answer(
        {
          status: index.complete ? "ready" : "not_ready",
          checks: index.complete
            ? { capabilities: "ok" }
            : { capabilities: "incomplete", chain: "ok", index_progress: "incomplete_history" },
          coverage: {
            cursor: id(1),
            history_start_hash: index.start,
            history_capabilities: index.complete
              ? { address_history: "complete", current_funds: "indexed" }
              : { address_history: "incomplete", current_funds: "unavailable" },
          },
        },
        index.complete ? 200 : 503,
      );
    if (url.pathname.startsWith("/transactions/count/"))
      return answer(
        url.pathname.endsWith("/count/") ? { regular: 1, coinbase: 9 } : { regular: 3_600, coinbase: 32_400 },
      );
    const [, , address, list] = url.pathname.split("/");
    if (list === "balance") return answer({ address, balance: index.balance });
    if (list === "transactions-count") return answer({ total: index.txs });
    if (list !== "utxos" && list !== "full-transactions") return answer({}, 404);
    const limit = Number(url.searchParams.get("limit"));
    const offset = Number(url.searchParams.get("offset"));
    offsets.push({ list, address, offset });
    if (index.lists === "hang") return;
    if (index.lists !== 200) return answer({ error: "x" }, index.lists);
    const total = list === "utxos" ? index.utxos : index.txs;
    const rows = Array.from({ length: Math.max(0, Math.min(limit, total - offset)) }, (_, i) => offset + i);
    return answer(
      list === "utxos"
        ? {
            total,
            utxos: rows.map((n) => ({
              outpoint: { transactionId: id(n), index: n },
              utxoEntry: {
                amount: String(BigInt(total - n) * COIN),
                scriptPublicKey: { version: 0, scriptPublicKey: "00" },
                scriptType: "pubkey",
                blockDaaScore: n,
                isCoinbase: false,
              },
            })),
          }
        : {
            total,
            transactions: rows.map((n) => ({
              transactionId: id(n),
              blockDaaScore: 1000 - n,
              blockTime: 1_700_000_000_000,
              received: String(BigInt(n + 1) * COIN),
              spent: "0",
            })),
          },
    );
  });
  // The smallest Engine.IO and Socket.IO handshake
  await page.routeWebSocket("**/ws/socket.io/**", (ws) => {
    ws.send('0{"sid":"a","upgrades":[],"pingInterval":25000,"pingTimeout":20000,"maxPayload":1000000}');
    ws.onMessage((message) => {
      if (message === "40") ws.send('40{"sid":"b"}');
    });
    dropFeed = () => void ws.close();
    sendBlock = (outputs, total) =>
      ws.send(
        "42" +
          JSON.stringify([
            "new-block",
            {
              block_hash: id(++block),
              timestamp: String(1_700_000_000_000 + block),
              txCount: 1,
              blueScore: String(block),
              difficulty: 1,
              txs: [
                {
                  txId: id(1000 + block),
                  outputTotalSompi: total,
                  outputs: Array(outputs).fill({ address: A, amount: String(COIN), isStealth: false }),
                },
              ],
            },
          ]),
      );
  });
  return {
    index,
    offsets,
    dropFeed: () => dropFeed(),
    sendBlock: (...a: Parameters<typeof sendBlock>) => sendBlock(...a),
  };
}

const click = (page: Page, where: "first" | "previous" | "next" | "last") =>
  page.getByRole("button", { name: `Go to ${where} page` }).click();
const requested = (offsets: { list: string; address: string; offset: number }[], list: string, address = A) => [
  ...new Set(offsets.filter((o) => o.list === list && o.address === address).map((o) => o.offset)),
];

test("23 transactions: Last shows the last three, Previous the page before", async ({ page }) => {
  const { offsets } = await serve(page, { txs: 23 });
  await page.goto(`/addresses/${A}`);
  const list = page.getByTestId("transactions-list");
  await expect(list.locator("tbody tr")).toHaveCount(10);
  await click(page, "last");
  await expect(list.locator("tbody tr")).toHaveCount(3);
  await expect(list.getByText("3 of 3")).toBeVisible();
  await expect(list.getByTestId("tx-amount").last()).toContainText("23");
  await click(page, "previous");
  await expect(list.getByText("2 of 3")).toBeVisible();
  await expect(list.getByTestId("tx-amount").first()).toContainText("11");
  expect(requested(offsets, "full-transactions")).toEqual([0, 20, 10]);
});

test("another address starts at its first page", async ({ page }) => {
  const { offsets } = await serve(page, { txs: 23 });
  await page.goto(`/addresses/${A}`);
  await click(page, "last");
  await expect(page.getByText("3 of 3")).toBeVisible();
  await page.evaluate((to) => {
    window.history.pushState({}, "", to);
    window.dispatchEvent(new PopStateEvent("popstate"));
  }, `/addresses/${B}`);
  await expect(page.getByText("1 of 3")).toBeVisible();
  expect(requested(offsets, "full-transactions", B)).toEqual([0]);
});

test("125 outputs: the total and the last 25 are reachable in the server's order", async ({ page }, info) => {
  const { offsets } = await serve(page, { utxos: 125 });
  await page.goto(`/addresses/${A}?tab=utxos`);
  const list = page.getByTestId("utxos-list");
  await expect(list.locator("tbody tr")).toHaveCount(50);
  await expect(list.locator("tbody tr").first()).toContainText("125");
  await expect(page.getByText("125", { exact: true })).toBeVisible();
  await click(page, "last");
  await expect(list.locator("tbody tr")).toHaveCount(25);
  await expect(list.locator("tbody tr").first()).toContainText("#100");
  await expect(list.locator("tbody tr").last()).toContainText("#124");
  expect(requested(offsets, "utxos")).toEqual([0, 100]);
  await page.screenshot({ path: info.outputPath("utxos-last-page.png"), fullPage: true });
});

for (const total of [49, 50, 51])
  test(`${total} outputs`, async ({ page }) => {
    await serve(page, { utxos: total });
    await page.goto(`/addresses/${A}?tab=utxos`);
    await expect(page.getByTestId("utxos-list").locator("tbody tr")).toHaveCount(Math.min(total, 50));
    await expect(page.getByRole("navigation", { name: "Pagination" })).toHaveCount(total > 50 ? 1 : 0);
  });

for (const [tab, name] of [
  ["transactions", "transactions"],
  ["utxos", "UTXOs"],
]) {
  test(`${name}: slow, failed, incomplete and verified empty answers differ`, async ({ page }, info) => {
    test.setTimeout(90_000);
    const { index } = await serve(page, { lists: "hang" });
    const list = page.getByTestId(`${tab}-list`);
    await page.goto(`/addresses/${A}?tab=${tab}`);
    await expect(list.getByText(`Loading ${name}...`)).toBeVisible();

    index.lists = 503;
    await page.reload();
    await expect(list.getByText(`Could not load ${name}`)).toBeVisible({ timeout: 30_000 }); // after the retries
    await expect(page.getByText(`No ${name}`)).toHaveCount(0);
    await page.screenshot({ path: info.outputPath(`${tab}-503.png`), fullPage: true });

    index.lists = 200;
    await list.getByRole("button", { name: "Try again" }).click();
    await expect(list).toHaveAttribute("data-state", "verified_empty");
    await expect(list.getByText(`This address has no ${name}.`)).toBeVisible();

    index.complete = false;
    await page.reload();
    await expect(list).toHaveAttribute("data-state", "unverified_empty");
    await expect(list.getByText(`No ${name} found so far`)).toBeVisible();
    await page.screenshot({ path: info.outputPath(`${tab}-incomplete.png`), fullPage: true });
  });

  test(`${name}: a page requested without a network is an error, not an empty list`, async ({ page, context }) => {
    await serve(page, { txs: 125, utxos: 125 });
    const list = page.getByTestId(`${tab}-list`);
    await page.goto(`/addresses/${A}?tab=${tab}`);
    await expect(list).toHaveAttribute("data-state", "rows");
    await context.setOffline(true);
    await click(page, "last");
    await expect(list.getByText(`Could not load ${name}`)).toBeVisible({ timeout: 30_000 });
    await context.setOffline(false);
    await expect(list).toHaveAttribute("data-state", "rows", { timeout: 30_000 });
  });
}

test("a live transaction shows the total of all its outputs, or that it is unknown", async ({ page }, info) => {
  const { sendBlock } = await serve(page);
  await page.goto("/transactions");
  const rows = page.locator("tbody tr");
  await expect(async () => {
    sendBlock(20, String(21n * COIN)); // 21 outputs; the event previews the last 20
    await expect(rows.first()).toContainText("21 QASPA", { timeout: 1000 });
  }).toPass();
  sendBlock(20, "9007199254741000000");
  await expect(rows.first()).toContainText("90,071,992,547.41 QASPA");
  for (const missing of [null, undefined]) {
    sendBlock(20, missing);
    await expect(rows.first()).toContainText("Unknown");
  }
  await expect(page.getByText("Total outputs (incl. change)").first()).toBeVisible();
  await page.screenshot({ path: info.outputPath("live-transactions.png"), fullPage: true });
});

test("the daily count is dated, and the block rate follows the live feed", async ({ page }) => {
  const { sendBlock, dropFeed } = await serve(page);
  await page.goto("/transactions");
  await expect(page.getByText(/^Accepted on \d{4}-\d{2}-\d{2} \(UTC\)$/)).toBeVisible();
  await expect(page.getByText("36,000", { exact: true })).toBeVisible();
  await expect(page.getByText("3,600 payments, 32,400 mining rewards")).toBeVisible();
  await expect(page.getByText(/TPS/)).toHaveCount(0);

  await page.goto("/blocks");
  const card = page.getByText("Blocks per second (last 30 s)").locator("..");
  await expect(card).toContainText("Measuring...");
  const blocks = setInterval(() => sendBlock(1, "1"), 100);
  try {
    await expect(card).toContainText(/\d+\.\d/, { timeout: 10_000 });
  } finally {
    clearInterval(blocks);
  }
  await page.routeWebSocket("**/ws/socket.io/**", (ws) => void ws.close()); // reconnects fail too
  dropFeed();
  await expect(card).toContainText("Unavailable", { timeout: 10_000 });
});

test("an open tab drops everything of the old chain when the API serves another one", async ({ page }, info) => {
  const { index, dropFeed } = await serve(page, { txs: 3, balance: String(512n * COIN) });
  await page.goto(`/addresses/${A}`);
  const list = page.getByTestId("transactions-list");
  await expect(page.getByText("512", { exact: false }).first()).toBeVisible();
  await expect(list.locator("tbody tr")).toHaveCount(3);
  await page.evaluate(() => Object.assign(window, { oldTab: true }));
  const oldTab = () => page.evaluate(() => "oldTab" in window);

  // The source goes away and the same chain comes back: the tab stays.
  index.api = "down";
  dropFeed();
  await page.waitForTimeout(4_000);
  index.api = "up";
  dropFeed();
  await expect(list).toHaveAttribute("data-state", "rows", { timeout: 20_000 });
  expect(await oldTab()).toBe(true);

  // Requests of the old chain are still waiting when the new one appears.
  index.lists = "hang";
  dropFeed();
  await page.waitForTimeout(4_000);
  Object.assign(index, { start: id(8), balance: "0", txs: 0, lists: 200 });
  await expect.poll(oldTab, { timeout: 30_000 }).toBe(false);
  await expect(list).toHaveAttribute("data-state", "verified_empty", { timeout: 20_000 });
  await expect(page.getByText("512")).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("after-switch.png"), fullPage: true });
});

test("the live list starts again after a lost connection", async ({ page }) => {
  const { sendBlock, dropFeed } = await serve(page);
  await page.goto("/transactions");
  const rows = page.locator("tbody tr");
  await expect(async () => {
    sendBlock(1, String(777n * COIN));
    await expect(rows.first()).toContainText("777 QASPA", { timeout: 1000 });
  }).toPass();
  dropFeed();
  await expect(async () => {
    sendBlock(1, String(5n * COIN));
    await expect(rows.first()).toContainText("5 QASPA", { timeout: 1000 });
  }).toPass({ timeout: 20_000 });
  await expect(page.getByText("777 QASPA")).toHaveCount(0);
});
