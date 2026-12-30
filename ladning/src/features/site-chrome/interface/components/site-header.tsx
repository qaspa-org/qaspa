import { LogoMark } from "../../../site-identity/interface/components/logo-mark";
import { CompactPrimaryNav, PrimaryNav } from "./primary-nav";
import { repoUrl } from "../../../site-identity/public";
import { GithubMark } from "../../../site-identity/interface/components/github-mark";
import { Search } from "lucide-react";
import { ThemeToggle } from "./theme-toggle";

export function SiteHeader(): React.ReactElement {
  return (
    <header
      data-global-header
      className="sticky top-0 z-40 border-b border-cyan-300/[0.1] bg-[var(--rr-header-bg)] shadow-[0_18px_60px_-42px_rgba(0,240,255,0.7)] backdrop-blur-xl"
    >
      <div
        aria-hidden="true"
        className="absolute inset-x-0 bottom-0 h-px bg-gradient-to-r from-transparent via-cyan-200/55 to-transparent"
      />
      <div className="mx-auto grid min-h-16 w-full min-w-0 max-w-7xl grid-cols-[minmax(0,1fr)_auto] items-center gap-3 px-4 py-3 sm:px-6 lg:min-h-14 lg:grid-cols-[minmax(220px,auto)_minmax(0,1fr)_auto] lg:py-1">
        <a
          href="/"
          className="group flex min-w-0 items-center gap-2.5 rounded-xl focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300"
        >
          <LogoMark
            size="xs"
            className="shadow-[0_0_26px_-10px_rgba(0,240,255,0.85)]"
          />
          <span className="min-w-0">
            <span className="block truncate font-mono text-sm font-semibold tracking-[0.12em] text-cyan-50 sm:text-[0.95rem] sm:tracking-[0.14em]">
              Qaspa
            </span>
            <span className="hidden text-[0.72rem] leading-4 text-slate-400 sm:block">
              Money for the quantum era
            </span>
          </span>
        </a>
        <div className="relative hidden min-w-0 lg:block lg:justify-self-center">
          <PrimaryNav />
        </div>
        <div className="flex min-w-0 items-center justify-end gap-2 lg:justify-end">
          <ThemeToggle />
          <a href={process.env.NEXT_PUBLIC_EXPLORER_URL || "https://testnet-explorer.qaspa.tech"} className="qaspa-header-action inline-flex items-center gap-2"><Search size={16} aria-hidden="true" /> Explorer</a>
          <a href={repoUrl} aria-label="Qaspa on GitHub" className="qaspa-header-action inline-flex items-center gap-2"><GithubMark size={17} /><span className="hidden sm:inline text-xs font-semibold">GitHub</span></a>
        </div>
      </div>
      <CompactPrimaryNav />
    </header>
  );
}
