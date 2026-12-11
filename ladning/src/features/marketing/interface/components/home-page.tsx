import { HomeFaq } from "./home-faq";
import { HomeFeatures } from "./home-features";
import { HomeFinalCta } from "./home-final-cta";
import "./home-landing.css";
import { HomeHero } from "./home-hero";
import { HomeMotionObserver } from "./home-motion-observer";

export const homeSeoDescription = "Qaspa is building independent proof-of-work digital cash for the quantum era. Post-quantum ownership from genesis, a blockDAG foundation and privacy by choice.";

export function HomePage(): React.ReactElement {
  return (
    <main id="content" className="rr-landing flex min-h-screen w-full flex-col pb-10 md:pb-14">
      <HomeMotionObserver />
      <HomeHero />
      <HomeFeatures />
      <div className="rr-home-faq-wrap rr-home-motion">
        <HomeFaq />
      </div>
      <HomeFinalCta />
    </main>
  );
}
