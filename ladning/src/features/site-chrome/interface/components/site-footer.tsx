import { ArrowUpRight, BookOpen } from "lucide-react";
import { GithubMark } from "../../../site-identity/interface/components/github-mark";
import { repoUrl, docsUrl, docsSiteUrl, researchUrl } from "../../../site-identity/public";
import { LogoMark } from "../../../site-identity/interface/components/logo-mark";

const footerResourceLinks = [
  { href: "#protocol", label: "Protocol" },
  { href: "#ownership", label: "Ownership" },
  { href: "#faq", label: "FAQ" },
] as const;

const footerDocsLinks = [
  { href: docsSiteUrl, label: "Overview" },
  { href: `${docsSiteUrl}guide/network`, label: "Join the Testnet" },
  { href: `${docsSiteUrl}pq-testnet-2/run-a-node`, label: "Run a node" },
  { href: `${docsSiteUrl}guide/post-quantum-payments`, label: "Wallet and payments" },
  { href: `${docsSiteUrl}guide/mining-rewards`, label: "Mining and rewards" },
  { href: researchUrl, label: "Research library" },
] as const;

const footerLegalLinks = [
  { href: `${docsUrl}/STATUS.md`, label: "Engineering status" },
  { href: `${docsUrl}/DECISION_REGISTER.md`, label: "Decision register" },
  { href: `${docsUrl}/LAUNCH_READINESS_CHECKLIST.md`, label: "Release readiness" },
  { href: `${repoUrl}/blob/master/LICENSE`, label: "License" },
] as const;

export function SiteFooter(): React.ReactElement {
  return (
      <footer className="site-footer relative isolate overflow-hidden border-t border-cyan-200/10 bg-[var(--rr-footer-bg)]">
        <div
          aria-hidden="true"
          className="absolute inset-x-0 top-0 h-px bg-gradient-to-r from-transparent via-cyan-200/45 to-transparent"
        />
        <div
          aria-hidden="true"
          className="absolute inset-0 -z-10 bg-[linear-gradient(var(--rr-page-grid)_1px,transparent_1px),linear-gradient(90deg,var(--rr-page-grid)_1px,transparent_1px),linear-gradient(180deg,var(--rr-surface-panel-muted),var(--rr-surface-card-strong))] bg-[size:56px_56px,56px_56px,auto]"
        />
        <div className="site-footer__main mx-auto grid w-full max-w-6xl gap-8 px-4 py-10 text-sm text-slate-400 sm:px-6 lg:grid-cols-[minmax(0,1fr)_minmax(540px,1.4fr)] lg:items-start">
          <div className="max-w-2xl">
            <a href="/" className="inline-flex min-w-0 items-center gap-3">
              <LogoMark size="sm" />
              <span className="min-w-0">
                <span className="block font-mono text-sm font-semibold tracking-[0.18em] text-cyan-100">
                  Qaspa
                </span>
              </span>
            </a>
            <p className="mt-5 max-w-xl text-base leading-7 text-slate-300">
              Digital cash built for the quantum era.
            </p>
            <div className="mt-6 grid gap-3 sm:grid-cols-2">
              <a
                className="qaspa-action group min-w-0"
                href={repoUrl}
                rel="noreferrer noopener"
                target="_blank"
              >
                <GithubMark size={16} className="shrink-0 text-cyan-200" />
                <span className="truncate">GitHub repository</span>
              </a>
              <a
                className="qaspa-action group min-w-0"
                href={researchUrl}
              >
                <BookOpen
                  aria-hidden="true"
                  className="size-4 shrink-0 text-cyan-200"
                />
                <span className="truncate">Research library</span>
              </a>
            </div>
          </div>
          <div className="grid grid-cols-2 gap-6 sm:grid-cols-3 lg:justify-self-end">
            <nav aria-label="Footer resources">
              <h2 className="font-mono text-xs font-semibold uppercase tracking-[0.18em] text-slate-400">
                Product
              </h2>
              <ul className="mt-3 grid gap-1">
                {footerResourceLinks.map((link) => (
                  <li key={link.href}>
                    <a
                      className="inline-flex min-h-11 items-center rounded-lg px-2 text-cyan-100 transition hover:bg-cyan-300/[0.07] hover:text-white"
                      href={link.href}
                    >
                      {link.label}
                    </a>
                  </li>
                ))}
              </ul>
            </nav>
            <nav aria-label="Footer documentation">
              <h2 className="font-mono text-xs font-semibold uppercase tracking-[0.18em] text-slate-400">
                Documentation
              </h2>
              <ul className="mt-3 grid gap-1">
                {footerDocsLinks.map((link) => (
                  <li key={link.href}>
                    <a className="inline-flex min-h-11 items-center rounded-lg px-2 text-cyan-100 transition hover:bg-cyan-300/[0.07] hover:text-white" href={link.href}>
                      {link.label}
                    </a>
                  </li>
                ))}
              </ul>
            </nav>
            <nav aria-label="Footer legal">
              <h2 className="font-mono text-xs font-semibold uppercase tracking-[0.18em] text-slate-400">
                Trust
              </h2>
              <ul className="mt-3 grid gap-1">
                {footerLegalLinks.map((link) => (
                  <li key={link.href}>
                    <a
                      className="inline-flex min-h-11 items-center rounded-lg px-2 text-cyan-100 transition hover:bg-cyan-300/[0.07] hover:text-white"
                      href={link.href}
                    >
                      {link.label}
                    </a>
                  </li>
                ))}
              </ul>
            </nav>
          </div>
        </div>
        <div className="site-footer__bottom mx-auto flex w-full max-w-6xl flex-col gap-3 border-t border-cyan-200/10 px-4 py-5 text-xs text-slate-400 sm:flex-row sm:items-center sm:justify-between sm:px-6">
          <p>© 2026 Qaspa contributors · Open-source project</p>
          <p>We use Google Analytics to measure visits and interactions using cookies and device data. <a className="text-cyan-100 underline" href="https://policies.google.com/technologies/partner-sites">How Google uses data</a>.</p>
          <a
            className="inline-flex min-h-11 items-center gap-2 rounded-lg px-2 text-cyan-100 transition hover:bg-cyan-300/[0.07] hover:text-white"
            href={`${repoUrl}/blob/master/CONTRIBUTING.md`}
          >
            <ArrowUpRight aria-hidden="true" className="size-4" />
            Contribute to Qaspa
          </a>
        </div>
      </footer>
  );
}
