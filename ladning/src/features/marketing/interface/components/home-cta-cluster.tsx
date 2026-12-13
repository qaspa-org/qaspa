import { ArrowUpRight } from "lucide-react";

export type HomeCtaClusterProps = {
  className?: string;
  primaryHref?: string;
  primaryLabel?: string;
  secondaryHref?: string;
  secondaryLabel?: string;
};

export function HomeCtaCluster({
  className = "",
  primaryHref = "#protocol",
  primaryLabel = "Explore the protocol",
  secondaryHref,
  secondaryLabel,
}: HomeCtaClusterProps): React.ReactElement {
  return (
    <div className={`flex flex-wrap items-center gap-3 ${className}`}>
      <a href={primaryHref} className="home-install-cta relative isolate inline-flex min-h-12 items-center justify-center rounded-xl border border-cyan-200/30 px-5 py-3 text-sm font-semibold text-cyan-50 transition focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300">
        <span className="relative z-10 inline-flex items-center gap-2">{primaryLabel}<ArrowUpRight size={16} aria-hidden="true" /></span>
      </a>
      {secondaryHref && secondaryLabel ? (
        <a href={secondaryHref} className="rr-home-source">{secondaryLabel} <ArrowUpRight size={14} aria-hidden="true" /></a>
      ) : null}
    </div>
  );
}
