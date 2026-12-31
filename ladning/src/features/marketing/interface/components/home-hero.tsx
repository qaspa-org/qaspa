import { ArrowUpRight } from "lucide-react";
import { GithubMark } from "../../../site-identity/interface/components/github-mark";
import FoldText from "../../../../../vendor/react-bits/fold-text";
import { HomeCtaCluster } from "./home-cta-cluster";
import { HomeHeroBackdrop } from "./home-hero-backdrop";
import { repoUrl } from "../../../site-identity/public";
import { HomeNetworkGlobe } from "./home-network-globe";

export function HomeHero(): React.ReactElement {
  return (
    <section className="rr-home-hero" aria-labelledby="rr-home-title">
      <HomeHeroBackdrop />
      <div aria-hidden="true" className="rr-home-hero__signal" />
      <div className="rr-home-hero__grid">
        <div className="rr-home-hero__intro rr-home-motion">
          <h1 id="rr-home-title">
            <span>
              <FoldText text="Money built for the quantum era" splitBy="word" hinge="top" foldStyle="paper" fontSize="inherit" fontWeight="inherit" color="inherit" duration={0.9} stagger={0.08} />
            </span>
            <strong>
              <FoldText text="Safe from the first block" splitBy="word" hinge="top" foldStyle="paper" fontSize="inherit" fontWeight="inherit" color="inherit" duration={0.9} stagger={0.08} />
            </strong>
          </h1>
          <p className="rr-home-hero__lead">
            Own your money on your terms. Qaspa starts with post-quantum protection from the first block, so there are no legacy coins to migrate or wallet deadlines to beat.
          </p>
          <div className="rr-home-hero__actions">
            <HomeCtaCluster className="rr-home-hero__install" />
            <a
              href={repoUrl}
              className="qaspa-action"
              target="_blank"
              rel="noopener noreferrer"
            >
              <GithubMark size={18} />
              Source code <ArrowUpRight size={14} aria-hidden="true" />
            </a>
          </div>
        </div>
        <HomeNetworkGlobe />
      </div>
      <div className="rr-home-hero__bottom">
        <a
          href="https://coinmarketcap.com/currencies/kaspa/"
          className="rr-home-hero__powered"
          target="_blank"
          rel="noopener noreferrer"
        >
          INDEPENDENT NETWORK · FORKED FROM <b>Kaspa code</b> <span>(Kaspa market cap $500M+)</span>
          <ArrowUpRight size={13} aria-hidden="true" />
        </a>
      </div>
    </section>
  );
}
