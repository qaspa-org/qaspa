import { chromium } from 'playwright';
import AxeBuilder from '@axe-core/playwright';

const browser = await chromium.launch({ headless: true });
try {
  for (const [name, port] of [['original', 18885], ['explicit-label', 18889], ['label-title-main', 18893]] as const) {
    const context = await browser.newContext();
    const page = await context.newPage();
    try {
      const response = await page.goto(`http://127.0.0.1:${port}/`, { waitUntil: 'networkidle' });
      await page.locator('input').waitFor();
      const results = await new AxeBuilder({ page }).analyze();
      console.log(JSON.stringify({ name, status: response?.status(), engine: results.testEngine, violations: results.violations.map(v => ({ id: v.id, impact: v.impact, nodes: v.nodes.map(n => ({ target: n.target, html: n.html.slice(0, 240) })) })) }));
    } finally { await context.close(); }
  }
} finally { await browser.close(); }
