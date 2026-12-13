// One actual installed Explorer page survives a Services A->B update, reconnects its real Socket.IO channel,
// refetches the authoritative API and then displays the confirmed post-update payment. No app/dev server is built.
// Dependencies come from the exact candidate's locked observer checkout, separate from the installed runtime.
import { createRequire } from "node:module";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const [source, evidence, address, epoch, candidate] = process.argv.slice(2);
if (!source || !evidence || !address || !epoch || !candidate) {
  throw new Error("source, evidence, covered address, final update epoch and candidate required");
}
const require = createRequire(resolve(source, "services/explorer/package.json"));
const { chromium, expect } = require("@playwright/test");
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFile = async (name, timeout = 900_000) => {
  const end = Date.now() + timeout;
  while (Date.now() < end) {
    if (existsSync(`${evidence}/${name}`)) return;
    await pause(500);
  }
  throw new Error(`timed out waiting for ${name}`);
};
// Independent integer-only display expectation, including the Explorer's two mandatory fractional digits.
const amount = (sompi) => {
  const n = BigInt(sompi);
  const whole = (n / 100000000n).toString().replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  const fraction = (n % 100000000n).toString().padStart(8, "0").replace(/0+$/, "").padEnd(2, "0");
  return `${whole}.${fraction}`;
};
const browser = await chromium.launch();
process.once("SIGTERM", async () => { await browser.close(); process.exit(143); });
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
const socket = { opened: 0, closed: 0, blocks: 0 };
let refetches = 0;
let baseline, afterUpdateBlocks, observingCandidate = false, successfulBalance, renderedBalance;
const requests = new WeakMap();
const atomic = (value) => {
  if (typeof value !== "string" || !/^(0|[1-9][0-9]*)$/.test(value)) throw new Error("non-canonical atomic balance");
  return value;
};
page.on("websocket", (ws) => {
  if (!ws.url().includes("/ws/socket.io")) return;
  socket.opened += 1;
  ws.on("close", () => socket.closed += 1);
  ws.on("framereceived", ({ payload }) => {
    if (typeof payload === "string" && payload.includes('"new-block"')) socket.blocks += 1;
  });
});
page.on("request", (r) => {
  if (r.method() !== "GET" || !new URL(r.url()).pathname.endsWith(`/addresses/${address}/balance`)) return;
  refetches += 1;
  // Only application requests begun after B completed, a reconnect and a new block hint can qualify.
  // page.request oracle calls are not page request events; pre-update/in-flight/failed calls never count.
  if (observingCandidate && socket.opened > baseline.opened && socket.closed > baseline.closed &&
      socket.blocks > afterUpdateBlocks) requests.set(r, { epoch, reconnect: socket.opened, blocks: socket.blocks });
});
page.on("response", async (response) => {
  const request = requests.get(response.request());
  if (!request || response.status() !== 200) return;
  try {
    const balance = atomic((await response.json()).balance);
    if (BigInt(balance) > BigInt(baseline.balanceSompi)) {
      successfulBalance = { ...request, balanceSompi: balance, display: amount(balance), status: response.status() };
    }
  } catch { /* Failed/incomplete/non-exact responses cannot satisfy the recovery assertion. */ }
});
const apiBalance = async () => {
  const response = await page.request.get(`http://127.0.0.1:8080/addresses/${address}/balance`);
  expect(response.status()).toBe(200);
  return atomic((await response.json()).balance);
};
try {
  await page.goto(`http://127.0.0.1:3000/addresses/${address}`);
  await expect(async () => expect(await page.getByTestId("balance").textContent()).toBe(amount(await apiBalance())))
    .toPass({ timeout: 60_000 });
  await expect(page.getByTestId("index-status")).toHaveCount(0);
  await expect.poll(() => socket.opened, { timeout: 60_000 }).toBeGreaterThan(0);
  const before = { ...socket, refetches, balanceSompi: await apiBalance(), epoch };
  baseline = before;
  await page.evaluate((value) => window.__qaspaUpdateDocument = value, epoch);
  await page.screenshot({ path: `${evidence}/browser-before-update.png`, fullPage: true });
  writeFileSync(`${evidence}/browser-ready`, JSON.stringify(before));
  await waitFile("browser-update-complete");
  expect(JSON.parse(readFileSync(`${evidence}/browser-update-complete`, "utf8"))).toEqual({ epoch, candidate });
  afterUpdateBlocks = socket.blocks;
  observingCandidate = true;
  await expect.poll(() => socket.opened, { timeout: 120_000 }).toBeGreaterThan(before.opened);
  await expect.poll(() => socket.closed, { timeout: 120_000 }).toBeGreaterThan(before.closed);
  await expect.poll(() => socket.blocks, { timeout: 120_000 }).toBeGreaterThan(afterUpdateBlocks);
  await expect.poll(() => Boolean(successfulBalance), { timeout: 120_000 }).toBe(true);
  await expect(page.getByTestId("index-status")).toHaveCount(0, { timeout: 120_000 });
  await expect(async () => {
    const observed = successfulBalance;
    expect(observed.epoch).toBe(epoch);
    expect(BigInt(observed.balanceSompi) > BigInt(before.balanceSompi)).toBe(true);
    expect(await page.getByTestId("balance").textContent()).toBe(observed.display);
    expect(await apiBalance()).toBe(observed.balanceSompi);
    renderedBalance = observed;
  })
    .toPass({ timeout: 60_000 });
  expect(await page.evaluate(() => window.__qaspaUpdateDocument)).toBe(epoch);
  await page.screenshot({ path: `${evidence}/browser-after-update.png`, fullPage: true });
  const recovered = { ...socket, refetches, epoch, candidate, successfulBalance: renderedBalance, document_retained: true };
  writeFileSync(`${evidence}/browser-recovered`, JSON.stringify(recovered));
  await waitFile("browser-payment.json");
  const payment = JSON.parse(readFileSync(`${evidence}/browser-payment.json`, "utf8"));
  expect(payment.update_epoch).toBe(epoch);
  const ready = await page.request.get("http://127.0.0.1:8080/ready");
  expect(ready.status()).toBe(200);
  await page.goto(`http://127.0.0.1:3000/addresses/${payment.to}`);
  await expect(page.getByTestId("balance")).toHaveText(amount(payment.amount), { timeout: 60_000 });
  await expect(page.getByTestId("balance-state")).toHaveCount(0);
  await page.goto(`http://127.0.0.1:3000/transactions/${payment.txid}`);
  await expect(page.getByTestId("tx-fee")).toHaveText(amount(payment.fee), { timeout: 60_000 });
  await expect(page.getByTestId("tx-kind")).toHaveText("PQ Payment");
  await expect(page.getByTestId("tx-status")).toHaveText("Accepted");
  await expect(page.getByTestId("output-kind").first()).toBeVisible();
  expect(await page.getByTestId("output-amount").allTextContents()).toContain(amount(payment.amount));
  await expect(page.getByTestId("input-amount-unknown")).toHaveCount(0);
  await page.screenshot({ path: `${evidence}/browser-post-update-payment.png`, fullPage: true });
  writeFileSync(`${evidence}/browser-update-receipt.json`, JSON.stringify({ before, recovered, payment,
    result: "PASS", scope: "final installed A->B epoch; successful app refetch with indexed payout increase; retained document; new payment" }, null, 2));
  console.log("== PILOT_BROWSER_UPDATE_PASS");
} catch (error) {
  await page.screenshot({ path: `${evidence}/browser-update-failed.png`, fullPage: true }).catch(() => {});
  throw error;
} finally {
  await browser.close();
}
