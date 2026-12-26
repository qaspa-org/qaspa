import { defineConfig } from "vitepress";

export default defineConfig({
  title: "Qaspa Docs",
  description: "Documentation for Qaspa: post-quantum digital cash from an independent genesis.",
  lang: "en-US",
  cleanUrls: true,
  head: [["link", { rel: "icon", href: "/icon.svg" }], ["meta", { name: "robots", content: "noindex, nofollow" }]],
  themeConfig: {
    logo: "/icon.svg",
    search: { provider: "local" },
    nav: [
      { text: "Guide", link: "/guide/overview" },
      { text: "Run a node", link: "/reference/generated/docs/guides/run-a-node" },
      { text: "Mine", link: "/reference/generated/docs/guides/mine" },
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
      { text: "Join the Testnet", items: [
        { text: "Run a node", link: "/reference/generated/docs/guides/run-a-node" },
        { text: "Create a wallet", link: "/reference/generated/docs/guides/create-a-wallet" },
        { text: "Mine", link: "/reference/generated/docs/guides/mine" }
      ] },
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
