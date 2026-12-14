import { ArrowUpRight, KeyRound, Layers, Pickaxe, ShieldCheck } from "lucide-react";
import AnimatedContent from "../../../../../vendor/react-bits/animated-content";
// import { HomeBenchmark } from "./home-benchmark";
import { docsUrl } from "../../../site-identity/public";

const advantages = [
  { icon: ShieldCheck, title: "Quantum-ready", tone: "cyan", text: "Every payment uses post-quantum locks." },
  { icon: Pickaxe, title: "Fair launch", tone: "lime", text: "Anyone can mine. No premine by design." },
  { icon: Layers, title: "Parallel blocks", tone: "lime", text: "Many blocks at once, one clear order." },
  { icon: KeyRound, title: "Your keys", tone: "cyan", text: "Only you can spend your coins." },
] as const;

export function HomeFeatures(): React.ReactElement {
  return (
    <>
      <section
        className="rr-home-section rr-home-compare"
        id="ownership"
        aria-labelledby="rr-compare-title"
      >
        <AnimatedContent distance={50} blur={6} duration={0.9}>
          <h2 id="rr-compare-title">The quantum question <em>at a glance</em></h2>
          <p className="quantum-comparison__intro">Future quantum computers could threaten today’s classical signatures. Qaspa is designed for post-quantum signatures from genesis.</p>
        </AnimatedContent>
        <div className="quantum-comparison" aria-label="Conceptual comparison of signature schemes">
          <div className="quantum-comparison__threat"><span className="quantum-comparison__atom" aria-hidden="true">✳</span><span>Future quantum attack</span></div>
          <div className="quantum-comparison__paths" aria-hidden="true"><span/><span/></div>
          <div className="quantum-comparison__choices">
            <div className="quantum-comparison__choice" data-kind="legacy">
              <svg viewBox="0 0 120 120" aria-hidden="true"><path d="M60 8 99 24v29c0 25-15 45-39 57C36 98 21 78 21 53V24Z"/><path className="quantum-comparison__crack" d="M68 25 55 46l12 9-16 28"/><text x="60" y="65" textAnchor="middle">₿</text></svg>
              <h3>Classical signatures</h3><p>May need a migration to new keys</p>
            </div>
            <div className="quantum-comparison__choice" data-kind="qaspa">
              <svg viewBox="0 0 120 120" aria-hidden="true"><path d="M60 8 99 24v29c0 25-15 45-39 57C36 98 21 78 21 53V24Z"/><path className="quantum-comparison__check" d="m42 59 12 12 24-28"/></svg>
              <h3>Post-quantum from genesis</h3><p>Designed for new keys from day one</p>
            </div>
          </div>
        </div>
        <a
          className="rr-home-hosting__link"
          href={`${docsUrl}/research/LEGACY_L1_PQ_TRANSITION_ECONOMICS_2026-12-11.md`}
        >
          Read the research <ArrowUpRight size={15} aria-hidden="true" />
        </a>
      </section>

      <section
        className="rr-home-section rr-home-advantages"
        id="protocol"
        aria-labelledby="rr-advantages-title"
      >
        <h2 id="rr-advantages-title" className="sr-only">
          Why Qaspa
        </h2>
        <AnimatedContent distance={60} stagger={0.12} duration={0.8} scale={0.96} threshold={0.2}>
        <ul className="rr-home-advantages__grid">
          {advantages.map(({ icon: Icon, title, text, tone }) => (
            <li key={title} className="rr-home-advantages__tile" data-tone={tone}>
              <div className="rr-home-advantages__head">
                <span className="rr-home-advantages__icon">
                  <Icon size={22} aria-hidden="true" />
                </span>
                <h3>{title}</h3>
              </div>
              <p>{text}</p>
            </li>
          ))}
        </ul>
        </AnimatedContent>
      </section>

      {/* Re-enable with the HomeBenchmark import when the pilot evidence belongs on the landing.
      <section className="rr-home-section rr-home-evidence" id="evidence" aria-labelledby="rr-evidence-title">
        <AnimatedContent distance={50} blur={6} duration={0.9}>
          <h2 id="rr-evidence-title">It already runs <em>in tests</em></h2>
        </AnimatedContent>
        <HomeBenchmark />
      </section>
      */}
    </>
  );
}
