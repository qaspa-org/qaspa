import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const root = new URL("../out/", import.meta.url);
const origin = "https://qaspa.tech";
const pages = [
  { file: "index.html", url: `${origin}/` },
  { file: "dag/index.html", url: `${origin}/dag/` },
];

for (const { file, url } of pages) {
  const html = await readFile(new URL(file, root), "utf8");
  assert.match(html, new RegExp(`<link rel="canonical" href="${url.replaceAll(".", "\\.")}"\\s*/?>`), `${file}: canonical`);
  assert.doesNotMatch(html, /<meta\s+name="robots"[^>]*content="[^"]*noindex/i, `${file}: indexing blocked`);
  assert(html.includes(`property="og:url" content="${url}"`), `${file}: Open Graph URL`);
}
const sitemap = await readFile(new URL("sitemap.xml", root), "utf8");
const urls = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map(match => match[1]).sort();
assert.deepEqual(urls, pages.map(page => page.url).sort(), "sitemap must list the canonical pages");
const robots = await readFile(new URL("robots.txt", root), "utf8");
assert.match(robots, /^Sitemap:\s*https:\/\/qaspa\.tech\/sitemap\.xml\s*$/im);
assert.match(robots, /^Disallow:\s*\/api\/\s*$/im);
assert.match(robots, /^Disallow:\s*\/ws\/\s*$/im);
const favicon = await readFile(new URL("favicon.ico", root));
assert.deepEqual([...favicon.subarray(0, 4)], [0, 0, 1, 0], "favicon must be an ICO image");
console.log("Landing discovery checks passed");
