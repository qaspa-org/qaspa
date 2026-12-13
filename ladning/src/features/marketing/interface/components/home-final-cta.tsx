import { HomeCtaCluster } from "./home-cta-cluster";
import { LogoMark } from "../../../site-identity/interface/components/logo-mark";
import { repoUrl, researchUrl } from "../../../site-identity/public";

export function HomeFinalCta(): React.ReactElement {
  return (
    <section
      aria-labelledby="home-final-title"
      className="home-final-cta mx-auto w-[calc(100%-2rem)] max-w-5xl sm:w-[calc(100%-3rem)]"
    >
      <div className="home-final-cta__card">
        <LogoMark className="home-final-cta__mark" />
        <h2 id="home-final-title" className="home-final-cta__headline">
          Own <span>the future of money</span>
        </h2>
        <HomeCtaCluster
          className="justify-center"
          primaryHref={repoUrl}
          primaryLabel="Explore source"
          secondaryHref={researchUrl}
          secondaryLabel="Research library"
        />
      </div>
    </section>
  );
}
