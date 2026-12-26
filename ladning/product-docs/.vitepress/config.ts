import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { defineConfig } from "vitepress";
import { guides, miningGuide, network, nodeGuide } from "../scripts/testnet-guides";

export default defineConfig({
  title: "Qaspa Docs",
  description: "Documentation for Qaspa: post-quantum digital cash from an independent genesis.",
  lang: "en-US",
  cleanUrls: true,
  head: [["link", { rel: "icon", href: "/icon.svg" }]],
  rewrites: Object.fromEntries(guides.map(({ generated, link }) => [generated, link.slice(1) + ".md"])),
  transformPageData(page) {
    const guide = guides.find(({ generated }) => generated === page.filePath);
    if (guide) {
      page.title = `${guide.text} on Qaspa ${network}`;
      page.description = guide.description;
    } else {
      // Keep reference snapshots out of search while allowing discovery from the introductory pages.
      const discover = ["index.md", "guide/overview.md", "guide/network.md"].includes(page.filePath);
      (page.frontmatter.head ??= []).push(["meta", { name: "robots", content: discover ? "noindex, follow" : "noindex, nofollow" }]);
    }
  },
  async buildEnd({ outDir }) {
    // Static hosts serve clean URLs from .html files. Keep old bookmarks without a second copy of each guide.
    for (const { generated, link, text } of guides) {
      const alias = path.join(outDir, generated.replace(/\.md$/, ".html"));
      await mkdir(path.dirname(alias), { recursive: true });
      await writeFile(alias, `<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>${text}</title><meta name="robots" content="noindex">
<script>location.replace("${link}" + location.search + location.hash)</script>
<noscript><meta http-equiv="refresh" content="0; url=${link}"></noscript></head>
<body><a href="${link}">${text}</a></body></html>`);
    }
  },
  themeConfig: {
    logo: "/icon.svg",
    search: { provider: "local" },
    nav: [
      { text: "Guide", link: "/guide/overview" },
      { text: nodeGuide.text, link: nodeGuide.link },
      { text: miningGuide.text, link: miningGuide.link },
      { text: "Operators", link: "/reference/generated/operator/runbook" },
      { text: "Protocol", link: "/reference/generated/docs/protocol/pq_payment_v1" },
      { text: "Status", link: "/reference/generated/docs/product/status" },
      { text: "Website", link: "https://qaspa.tech" }
    ],
    sidebar: [
      { text: "Introduction", items: [
        { text: "Overview", link: "/guide/overview" },
        { text: "Network and launch", link: "/guide/network" },
        { text: "Source and development", link: "/guide/development" }
      ] },
      { text: `Join ${network}`, items: guides.map(({ text, link }) => ({ text, link })) },
      { text: "Operator guides", items: [
        { text: "Node operator runbook", link: "/reference/generated/operator/runbook" },
        { text: "Node and bridge contract", link: "/reference/generated/operator/readme" },
        { text: "Bridge reference", link: "/reference/generated/bridge/docs/readme" },
        { text: "Services runbook", link: "/reference/generated/services/release-bundle/runbook" }
      ] },
      { text: "Protocol and services", items: [
        { text: "PQ payment candidate", link: "/reference/generated/docs/protocol/pq_payment_v1" },
        { text: "API endpoints", link: "/reference/generated/docs/explorer/05_go_rest_api_endpoints_contract" },
        { text: "Development guide", link: "/reference/generated/docs/development" }
      ] },
      { text: "Project status", items: [
        { text: "Current status", link: "/reference/generated/docs/product/status" },
        { text: "MVP scope", link: "/reference/generated/docs/product/qaspa_mvp" },
        { text: "Launch readiness", link: "/reference/generated/docs/product/launch_readiness_checklist" }
      ] }
    ],
    socialLinks: [{ icon: "github", link: "https://github.com/qaspa-org/qaspa" }],
    footer: { message: "Qaspa is under active development. References may describe candidate or controlled networks." }
  }
});
