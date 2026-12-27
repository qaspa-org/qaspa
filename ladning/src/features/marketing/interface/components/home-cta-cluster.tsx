import { ArrowUpRight } from "lucide-react";
import { docsSiteUrl } from "../../../site-identity/public";

export type HomeCtaClusterProps = {
  className?: string;
  primaryHref?: string;
  primaryLabel?: string;
  secondaryHref?: string;
  secondaryLabel?: string;
};

export function HomeCtaCluster({
  className = "",
  primaryHref = docsSiteUrl,
  primaryLabel = "Explore the documentation",
  secondaryHref,
  secondaryLabel,
}: HomeCtaClusterProps): React.ReactElement {
  return (
    <div className={`flex flex-wrap items-center gap-3 ${className}`}>
      <a href={primaryHref} className="qaspa-action qaspa-action--primary">
        <span className="relative z-10 inline-flex items-center gap-2">{primaryLabel}<ArrowUpRight size={16} aria-hidden="true" /></span>
      </a>
      {secondaryHref && secondaryLabel ? (
        <a href={secondaryHref} className="qaspa-action">{secondaryLabel} <ArrowUpRight size={14} aria-hidden="true" /></a>
      ) : null}
    </div>
  );
}
