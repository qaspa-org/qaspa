import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { renderMermaidSVG } from "beautiful-mermaid";
import { defineConfig } from "vitepress";
import { guides, nav, network, origin, references, sidebar } from "../scripts/pages";
import { googleAnalyticsScript } from "../../src/features/site-analytics/google-analytics";

export default defineConfig({
  title: "Qaspa Docs",
  description: "Learn about Qaspa, run a node, back up a wallet and try solo CPU mining on the Qaspa test network.",
  lang: "en-US",
  cleanUrls: true,
  srcExclude: ["README.md"],
  head: [["link", { rel: "icon", href: "/icon.svg" }], ["script", { id: "qaspa-google-analytics" }, googleAnalyticsScript]],
  sitemap: { hostname: origin },
  rewrites: Object.fromEntries(guides.map(({ generated, link }) => [generated, link.slice(1) + ".md"])),
  transformPageData(page) {
    const route = "/" + page.relativePath.replace(/(^|\/)index\.md$/, "$1").replace(/\.md$/, "");
    const guide = guides.find(item => item.link === route);
    const reference = references.find(item => item.link === route);
    if (guide) {
      page.title = `${guide.text} on Qaspa ${network}`;
      page.description = guide.description;
    } else if (reference) {
      page.title = reference.text;
      page.description = reference.description;
    }
    const url = origin + route;
    (page.frontmatter.head ??= []).push(
      ["link", { rel: "canonical", href: url }],
      ["meta", { property: "og:url", content: url }],
      ["meta", { property: "og:type", content: route === "/" ? "website" : "article" }],
      ["meta", { property: "og:title", content: page.title }],
      ["meta", { property: "og:description", content: page.description }],
      ["meta", { property: "og:site_name", content: "Qaspa Docs" }],
      ["meta", { property: "og:image", content: origin + "/social-docs-v2.jpg" }],
      ["meta", { property: "og:image:width", content: "1200" }],
      ["meta", { property: "og:image:height", content: "630" }],
      ["meta", { property: "og:image:alt", content: "Qaspa Docs: Build on the testnet" }],
      ["meta", { name: "twitter:card", content: "summary_large_image" }],
      ["meta", { name: "twitter:image", content: origin + "/social-docs-v2.jpg" }]
    );
  },
  transformHead({ page }) {
    if (page === "404.md") return [["meta", { name: "robots", content: "noindex" }]];
  },
  markdown: {
    config(md) {
      // Keep wide reference tables scrollable without moving the rest of the article.
      md.renderer.rules.table_open = () => '<div class="table-scroll" tabindex="0"><table>\n';
      md.renderer.rules.table_close = () => "</table></div>\n";

      const fence = md.renderer.rules.fence!;
      md.renderer.rules.fence = (tokens, index, options, env, self) => {
        const token = tokens[index];
        const [language, ...words] = token.info.trim().split(/\s+/);
        if (language !== "mermaid") return fence(tokens, index, options, env, self);
        const alt = md.utils.escapeHtml(words.join(" "));
        if (!alt) throw new Error("Add a text alternative after the mermaid fence label");
        // Isolate SVG styles and marker IDs. No diagram runtime or font requests in the browser.
        const svg = renderMermaidSVG(token.content, {
          bg: "#101c2e", fg: "#e7f8fc", accent: "#58ebdf", surface: "#163347",
          border: "#47bdc9", line: "#58ebdf", padding: 20, layerSpacing: 28
        }).replace(/@import[^\n]+/g, "");
        const src = Buffer.from(svg).toString("base64");
        return `<img class="flow-diagram" src="data:image/svg+xml;base64,${src}" alt="${alt}">`;
      };
    }
  },
  async buildEnd({ outDir }) {
    await writeFile(path.join(outDir, "robots.txt"), `User-agent: *\nAllow: /\n\nSitemap: ${origin}/sitemap.xml\n`);
    // Preserve deep links, including fragments, without duplicating guides in search.
    for (const { generated, link, text } of guides) {
      const alias = path.join(outDir, generated.replace(/\.md$/, ".html"));
      await mkdir(path.dirname(alias), { recursive: true });
      await writeFile(alias, `<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>${text}</title><meta name="robots" content="noindex">
<link rel="canonical" href="${origin}${link}">
<script>location.replace("${link}" + location.search + location.hash)</script>
<noscript><meta http-equiv="refresh" content="0; url=${link}"></noscript></head>
<body><a href="${link}">${text}</a></body></html>`);
    }
  },
  themeConfig: {
    logo: "/icon.svg",
    search: { provider: "local" },
    nav,
    sidebar,
    outline: { level: [2, 3] },
    socialLinks: [{ icon: "github", link: "https://github.com/qaspa-org/qaspa" }],
    footer: { message: '<a href="https://qaspa.tech">Qaspa website</a> · <a href="https://github.com/qaspa-org/qaspa/issues">Report a problem</a>' }
  }
});
