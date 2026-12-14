import { HomeFaq } from "./home-faq";
import { HomeFaqBackdrop } from "./home-faq-backdrop";
import { HomeFeatures } from "./home-features";
import { HomeFinalCta } from "./home-final-cta";
import "./home-landing.css";
import "./home-minimal.css";
import { HomeCursor } from "./home-cursor";
import { HomeHero } from "./home-hero";
import { LiveDagPanel } from "../../../live-dag/interface/live-dag-panel";
import { HomeMotionObserver } from "./home-motion-observer";

export const homeSeoDescription = "Qaspa is building independent proof-of-work digital cash for the quantum era. Post-quantum ownership from genesis, a blockDAG foundation and privacy by choice.";

export function HomePage(): React.ReactElement {
  return (
    <main id="content" className="rr-landing flex min-h-screen w-full flex-col pb-10 md:pb-14">
      <HomeCursor />
      <HomeMotionObserver />
      <HomeHero />
      <LiveDagPanel />
      <HomeFeatures />
      <div className="rr-home-faq-wrap rr-home-motion">
        <HomeFaqBackdrop />
        <HomeFaq />
      </div>
      <HomeFinalCta />
    </main>
  );
}
