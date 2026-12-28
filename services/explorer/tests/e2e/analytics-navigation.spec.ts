import { expect, test } from "@playwright/test";

test("Explore opens reliably on hover, click and keyboard", async ({ page }) => {
  await page.goto("/analytics");
  const explore = page.getByRole("button", { name: "Explore" });
  const blocks = page.locator("#header").getByRole("link", { name: "Blocks", exact: true });
  await explore.hover();
  await expect(blocks).toBeVisible();
  await explore.click();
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
  await page.route("**/info/coinsupply", async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 5000));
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
  await expect(page.getByText("1 QAS", { exact: true })).toBeVisible({ timeout: 10000 });
});
