import { test, expect } from '@playwright/test';

test.describe('Home Page', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
  });

  test('should load the homepage without errors', async ({ page }) => {
    // Check no JavaScript errors in console
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));

    await page.waitForLoadState('networkidle');

    // Check page title
    await expect(page).toHaveTitle(/Qaspa|Explorer/i);

    // Report any JS errors
    if (errors.length > 0) {
      console.log('JavaScript errors found:', errors);
    }
    expect(errors.length).toBe(0);
  });

  test('should display navigation links', async ({ page }) => {
    // Check for navigation links (more resilient than checking for header element)
    await page.waitForLoadState('networkidle');
    const analyticsLink = page.getByRole('link', { name: /analytics/i }).first();
    await expect(analyticsLink).toBeVisible({ timeout: 10000 });
  });

  test('should display content after loading', async ({ page }) => {
    // Wait for page to load
    await page.waitForLoadState('networkidle');
    await page.waitForTimeout(3000);

    // Check that page has meaningful content (not empty)
    const body = await page.textContent('body');
    expect(body?.length).toBeGreaterThan(100);
  });

  test('should have working navigation links', async ({ page }) => {
    // Check blocks link
    const blocksLink = page.getByRole('link', { name: /blocks/i }).first();
    if (await blocksLink.isVisible()) {
      await expect(blocksLink).toHaveAttribute('href', /blocks/);
    }
  });

  test('should not have 404 API errors', async ({ page }) => {
    const failedRequests: string[] = [];

    page.on('response', (response) => {
      const url = response.url();
      const isApiCall = url.includes('localhost:8080') || url.includes('api.qaspa');
      if (isApiCall && response.status() === 404) {
        failedRequests.push(`${response.status()} ${url}`);
      }
    });

    await page.waitForLoadState('networkidle');
    await page.waitForTimeout(3000);

    if (failedRequests.length > 0) {
      console.log('Failed API requests:', failedRequests);
    }
    expect(failedRequests.length).toBe(0);
  });
});
