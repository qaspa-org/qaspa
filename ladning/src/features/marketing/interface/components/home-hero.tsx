import { ArrowUpRight } from "lucide-react";
import { GitBranch } from "lucide-react";
import { HomeCtaCluster } from "./home-cta-cluster";
import { HomeHeroBackdrop } from "./home-hero-backdrop";
import { HomeHeroVideo } from "./home-hero-video";
import { HomeProviders } from "./home-providers";
import { repoUrl, docsUrl } from "../../../site-identity/public";
// import { HomeVisualPreview } from "./home-visual-preview";

export function HomeHero(): React.ReactElement {
  return (
    <section className="rr-home-hero" aria-labelledby="rr-home-title">
      <HomeHeroBackdrop />
      <div aria-hidden="true" className="rr-home-hero__signal" />
      <div className="rr-home-hero__grid">
        <div className="rr-home-hero__intro rr-home-motion">
          <h1 id="rr-home-title">
            The new era of
            <br />
            <span>quantum-resistant money</span>
            <strong>Ownership from genesis</strong>
          </h1>
          <p className="rr-home-hero__lead">
            Qaspa is building independent proof-of-work digital cash with post-quantum spending from the first monetary output. No inherited classical balances. No initial wallet migration debt.
          </p>
          <div className="rr-home-hero__actions">
            <HomeCtaCluster className="rr-home-hero__install" />
            <a
              href={repoUrl}
              className="rr-home-source"
              target="_blank"
              rel="noopener noreferrer"
            >
              <GitBranch size={18} aria-hidden="true" />
              Source code <ArrowUpRight size={14} aria-hidden="true" />
            </a>
          </div>
          <p className="rr-home-hero__fine">
            In development · Controlled pilot evidence
          </p>
        </div>
        <div className="rr-home-hero__visual rr-home-motion">
          <HomeHeroVideo />
    
        </div>
      </div>
      <div className="rr-home-hero__bottom">
        <a
          href={`${repoUrl}#vision`}
          className="rr-home-hero__powered"
          target="_blank"
          rel="noopener noreferrer"
        >
          BUILT ON <b>Rusty Kaspa</b>
          <ArrowUpRight size={13} aria-hidden="true" />
        </a>
        <HomeProviders />
        <a
          href={`${docsUrl}/QASPA_MVP.md`}
          className="text-xs text-cyan-200 underline decoration-cyan-200/40 underline-offset-4 hover:text-cyan-100"
        >
          Explore the network architecture
        </a>
      </div>
    </section>
  );
}
