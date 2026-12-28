import { expect, test } from "@playwright/test";

test("Explore opens reliably on hover, click and keyboard", async ({ page }) => {
  await page.goto("/analytics");
  const explore = page.getByRole("button", { name: "Explore" });
  const blocks = page.locator("#header").getByRole("link", { name: "Blocks", exact: true });
  await explore.hover();
  await expect(blocks).toBeVisible();
  await explore.click();
  await expect(blocks).toBeVisible();
  await explore.click();
  await expect(blocks).toBeHidden();
  await explore.press("Enter");
  await expect(blocks).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(blocks).toBeHidden();
  await explore.press("Enter");
  await expect(blocks).toBeVisible();
  await blocks.click();
  await expect(page).toHaveURL(/\/blocks$/);
  await explore.hover();
  await expect(blocks).toBeVisible();
});

test("analytics shows independent sections and visible values during a slow request", async ({ page }) => {
  let stealthRequests = 0;
  await page.route("**/stealth/stats", async (route) => { stealthRequests++; await route.abort(); });
  let releaseSupply!: () => void;
  const supplyPending = new Promise<void>((resolve) => { releaseSupply = resolve; });
  await page.route("**/info/coinsupply", async (route) => {
    await supplyPending;
    await route.fulfill({ json: { circulatingSompi: "100000000" } });
  });
  await page.route("**/info/hashrate", (route) => route.fulfill({ json: { available: true, hashrate_formatted: "42 H/s", difficulty: 100 } }));
  await page.goto("/analytics");
  await expect(page.getByRole("heading", { name: "Historical Data" })).toBeVisible();
  const value = page.getByText("42 H/s");
  await expect(value).toBeVisible();
  await expect(value).not.toHaveCSS("color", "rgba(0, 0, 0, 0)");
  await expect(page.getByText("Loading…").first()).toBeVisible();
  expect(stealthRequests).toBe(0);
  releaseSupply();
  await expect(page.getByText("1 QAS", { exact: true })).toBeVisible();
});


test("saved analytics history hydrates and is restored", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => { if (message.type() === "error") errors.push(message.text()); });
  await page.addInitScript(() => {
    const timestamp = Date.now();
    localStorage.setItem("analytics-mempool-history", JSON.stringify([{ timestamp, value: 7 }]));
    localStorage.setItem("analytics-fee-history-observed-v2", JSON.stringify([{ timestamp, low: 1, normal: 2, high: 3 }]));
  });
  await page.route("**/mempool/**", (route) => route.abort());
  await page.route("**/info/fee-estimate", (route) => route.abort());
  await page.goto("/analytics");
  await expect(page.getByText("Collecting data... (1/2 points)")).toHaveCount(2);
  expect(errors.filter((message) => /hydrat/i.test(message))).toEqual([]);
});

test("social previews describe the current Qaspa page", async ({ page }) => {
  await page.goto("/blocks/example-block");
  await expect(page).toHaveTitle("Block example-block | Qaspa Explorer");
  await expect(page.locator('meta[property="og:title"]')).toHaveAttribute("content", "Block example-block | Qaspa Explorer");
  await expect(page.locator('meta[property="og:description"]')).toHaveAttribute("content", /Qaspa block/);
  await expect(page.locator('link[rel="icon"][type="image/svg+xml"]')).toHaveAttribute("href", "/icon.svg");
  await expect(page.locator('link[rel="apple-touch-icon"]')).toHaveAttribute("href", "/apple-touch-icon.png");
});
