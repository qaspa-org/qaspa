import { chromium } from 'playwright';
const browser = await chromium.launch({ headless: true });
try {
  for (const [port, label] of [[18890, 'Address'], [18891, 'Search']] as const) {
    const page = await browser.newPage();
    try {
      await page.goto(`http://127.0.0.1:${port}/`, { waitUntil: 'networkidle' });
      const backgrounds = await page.getByRole('textbox', { name: label }).evaluate(element => {
        const colors: string[] = [];
        for (let current: Element | null = element; current; current = current.parentElement) {
          const color = getComputedStyle(current).backgroundColor;
          if (!colors.includes(color)) colors.push(color);
        }
        return colors;
      });
      console.log(JSON.stringify({ port, backgrounds }));
    } finally { await page.close(); }
  }
} finally { await browser.close(); }
