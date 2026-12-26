import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { origin, sidebar } from "../scripts/pages.ts";

// Check the published outputs, including rewritten URLs, without starting a browser.
const outDir = path.join(import.meta.dirname, "dist");
const links = sidebar.flatMap(group => group.items.map(item => item.link));
const xml = await readFile(path.join(outDir, "sitemap.xml"), "utf8");
const urls = Array.from(xml.matchAll(/<loc>([^<]+)<\/loc>/g), match => match[1]);
const routes = ["/", ...links];
assert.deepEqual(urls.sort(), routes.map(route => origin + route).sort(),
  "The public pages in the sidebar and sitemap must match");

const titles = new Set<string>();
const descriptions = new Set<string>();
for (const route of routes) {
  const file = route.endsWith("/") ? route + "index" : route;
  const html = await readFile(path.join(outDir, file.slice(1) + ".html"), "utf8");
  const head = html.split("</head>", 1)[0];
  const title = head.match(/<title>(.+?)<\/title>/)?.[1];
  const description = head.match(/<meta name="description" content="([^"]+)"/)?.[1];
  assert(title && !titles.has(title), `Missing or duplicate title at ${route}`);
  assert(description && !descriptions.has(description), `Missing or duplicate description at ${route}`);
  titles.add(title);
  descriptions.add(description);
  assert(head.includes(`rel="canonical" href="${origin}${route}"`), `Wrong canonical at ${route}`);
  assert.doesNotMatch(head, /<meta [^>]*name="robots"[^>]*noindex/i, `Blocked indexing at ${route}`);
}
