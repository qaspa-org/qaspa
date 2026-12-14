import { ArrowUpRight, Check, KeyRound, Layers, Pickaxe, ShieldCheck, X } from "lucide-react";
import AnimatedContent from "../../../../../vendor/react-bits/animated-content";
// import { HomeBenchmark } from "./home-benchmark";
import { LogoMark } from "../../../site-identity/interface/components/logo-mark";
import { docsUrl } from "../../../site-identity/public";

const legacyChains = [
  { name: "Bitcoin", icon: "bitcoin", color: "#f7931a" },
  { name: "Ethereum", icon: "ethereum", color: "#627eea" },
  { name: "BNB Chain", icon: "binance", color: "#f3ba2f" },
  { name: "XRP", icon: "xrp", color: "#e6ebef" },
  { name: "Solana", icon: "solana", color: "#9945ff" },
  { name: "Dogecoin", icon: "dogecoin", color: "#c2a633" },
  { name: "Cardano", icon: "cardano", color: "#3b7bff" },
  { name: "Litecoin", icon: "litecoin", color: "#a6a9aa" },
  { name: "TON", icon: "ton", color: "#2aabee" },
  { name: "Polkadot", icon: "polkadot", color: "#e6007a" },
  { name: "Chainlink", icon: "chainlink", color: "#375bd2" },
  { name: "Polygon", icon: "polygon", color: "#8247e5" },
  { name: "Stellar", icon: "stellar", color: "#c8d0d8" },
] as const;

const comparison = [
  {
    legacy: "Locks that future quantum computers could break",
    qaspa: "Quantum-ready locks from day one",
  },
  {
    legacy: "A fix is promised, not delivered",
    qaspa: "Nothing to fix later",
  },
  {
    legacy: "Move your coins in time, or risk losing access",
    qaspa: "Nothing to move",
  },
] as const;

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
          <h2 id="rr-compare-title">
            Built for quantum computers
            <br />
            <em>Not patched for them later</em>
          </h2>
        </AnimatedContent>
        <AnimatedContent className="rr-home-compare__table" distance={70} stagger={0.18} duration={0.9} threshold={0.15}>
          <div className="rr-home-compare__col" data-tone="legacy">
            <header className="rr-home-compare__head">
              <h3>Popular blockchains</h3>
              <p>Locks designed before quantum computers.</p>
            </header>
            <ul className="rr-home-compare__logos" aria-label={`${legacyChains.map((chain) => chain.name).join(", ")} and thousands of other blockchains`}>
              {legacyChains.map(({ name, icon, color }) => (
                <li key={name}>
                  <span
                    aria-hidden="true"
                    className="rr-home-compare__logo"
                    style={{ "--logo": `url(/chains/${icon}.svg)`, "--brand": color } as React.CSSProperties}
                  />
                  {name}
                </li>
              ))}
              <li className="rr-home-compare__more">and thousands of other blockchains</li>
            </ul>
            <figure className="rr-home-compare__chart rr-home-motion">
              <svg viewBox="0 0 320 130" role="img" aria-label="Illustration of a sudden price crash after a quantum break">
                <defs>
                  <linearGradient id="crash-fill" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0" stopColor="#ff5d6c" stopOpacity="0.35" />
                    <stop offset="1" stopColor="#ff5d6c" stopOpacity="0" />
                  </linearGradient>
                </defs>
                <path d="M0 40 L40 34 L80 42 L120 30 L160 36 L196 28 L214 96 L232 78 L250 112 L320 124 L320 130 L0 130Z" fill="url(#crash-fill)" />
                <path className="rr-home-compare__line" pathLength={1} d="M0 40 L40 34 L80 42 L120 30 L160 36 L196 28 L214 96 L232 78 L250 112 L320 124" />
                <line x1="196" y1="8" x2="196" y2="130" className="rr-home-compare__marker" />
                <text x="190" y="18" textAnchor="end" className="rr-home-compare__marker-label">Quantum break</text>
              </svg>
              <figcaption>Illustration of a possible scenario, not a forecast</figcaption>
            </figure>
            <ul className="rr-home-compare__rows">
              {comparison.map((row) => (
                <li key={row.legacy}>
                  <X size={18} aria-hidden="true" />
                  {row.legacy}
                </li>
              ))}
            </ul>
          </div>
          <div className="rr-home-compare__col" data-tone="qaspa">
            <header className="rr-home-compare__head">
              <h3>Qaspa</h3>
              <p>Locks designed for them, from block one.</p>
            </header>
            <ul className="rr-home-compare__logos rr-home-compare__logos--single" aria-label="Qaspa, post-quantum from the first block">
              <li className="rr-home-compare__self">
                <LogoMark />
                Qaspa
              </li>
              <li className="rr-home-compare__more">post-quantum from the first block</li>
            </ul>
            <div className="rr-home-compare__brand" aria-hidden="true">
              <svg viewBox="0 0 240 240" className="rr-home-shield">
                <circle className="rr-home-shield__pulse" cx="120" cy="120" r="40" />
                <circle className="rr-home-shield__pulse rr-home-shield__pulse--late" cx="120" cy="120" r="40" />
                <g className="rr-home-shield__rays">
                  <g transform="rotate(12 120 120)" style={{ "--d": "0.00s" } as React.CSSProperties}>
                    <line className="rr-home-bolt rr-home-bolt--in" x1="238" y1="120" x2="224" y2="120" />
                    <g transform="rotate(-40 192 120)">
                      <line className="rr-home-bolt rr-home-bolt--out" x1="192" y1="120" x2="204" y2="120" />
                    </g>
                    <circle className="rr-home-spark" cx="192" cy="120" r="6" />
                  </g>
                  <g transform="rotate(57 120 120)" style={{ "--d": "0.31s" } as React.CSSProperties}>
                    <line className="rr-home-bolt rr-home-bolt--in" x1="238" y1="120" x2="224" y2="120" />
                    <g transform="rotate(-33 192 120)">
                      <line className="rr-home-bolt rr-home-bolt--out" x1="192" y1="120" x2="204" y2="120" />
                    </g>
                    <circle className="rr-home-spark" cx="192" cy="120" r="6" />
                  </g>
                  <g transform="rotate(102 120 120)" style={{ "--d": "0.62s" } as React.CSSProperties}>
                    <line className="rr-home-bolt rr-home-bolt--in" x1="238" y1="120" x2="224" y2="120" />
                    <g transform="rotate(42 192 120)">
                      <line className="rr-home-bolt rr-home-bolt--out" x1="192" y1="120" x2="204" y2="120" />
                    </g>
                    <circle className="rr-home-spark" cx="192" cy="120" r="6" />
                  </g>
                  <g transform="rotate(147 120 120)" style={{ "--d": "0.93s" } as React.CSSProperties}>
                    <line className="rr-home-bolt rr-home-bolt--in" x1="238" y1="120" x2="224" y2="120" />
                    <g transform="rotate(-41 192 120)">
                      <line className="rr-home-bolt rr-home-bolt--out" x1="192" y1="120" x2="204" y2="120" />
                    </g>
                    <circle className="rr-home-spark" cx="192" cy="120" r="6" />
                  </g>
                  <g transform="rotate(192 120 120)" style={{ "--d": "1.24s" } as React.CSSProperties}>
                    <line className="rr-home-bolt rr-home-bolt--in" x1="238" y1="120" x2="224" y2="120" />
                    <g transform="rotate(-48 192 120)">
                      <line className="rr-home-bolt rr-home-bolt--out" x1="192" y1="120" x2="204" y2="120" />
                    </g>
                    <circle className="rr-home-spark" cx="192" cy="120" r="6" />
                  </g>
                  <g transform="rotate(237 120 120)" style={{ "--d": "1.55s" } as React.CSSProperties}>
                    <line className="rr-home-bolt rr-home-bolt--in" x1="238" y1="120" x2="224" y2="120" />
                    <g transform="rotate(30 192 120)">
                      <line className="rr-home-bolt rr-home-bolt--out" x1="192" y1="120" x2="204" y2="120" />
                    </g>
                    <circle className="rr-home-spark" cx="192" cy="120" r="6" />
                  </g>
                  <g transform="rotate(282 120 120)" style={{ "--d": "1.86s" } as React.CSSProperties}>
                    <line className="rr-home-bolt rr-home-bolt--in" x1="238" y1="120" x2="224" y2="120" />
                    <g transform="rotate(-28 192 120)">
                      <line className="rr-home-bolt rr-home-bolt--out" x1="192" y1="120" x2="204" y2="120" />
                    </g>
                    <circle className="rr-home-spark" cx="192" cy="120" r="6" />
                  </g>
                  <g transform="rotate(327 120 120)" style={{ "--d": "2.17s" } as React.CSSProperties}>
                    <line className="rr-home-bolt rr-home-bolt--in" x1="238" y1="120" x2="224" y2="120" />
                    <g transform="rotate(39 192 120)">
                      <line className="rr-home-bolt rr-home-bolt--out" x1="192" y1="120" x2="204" y2="120" />
                    </g>
                    <circle className="rr-home-spark" cx="192" cy="120" r="6" />
                  </g>
                </g>
                <circle className="rr-home-shield__ring" cx="120" cy="120" r="72" />
                <circle className="rr-home-shield__ring-inner" cx="120" cy="120" r="56" />
              </svg>
              <LogoMark />
              <span className="rr-home-shield__tag rr-home-shield__tag--attack">Quantum attack</span>
              <span className="rr-home-shield__tag rr-home-shield__tag--key">Your key</span>
            </div>
            <ul className="rr-home-compare__rows">
              {comparison.map((row) => (
                <li key={row.qaspa}>
                  <Check size={18} aria-hidden="true" />
                  {row.qaspa}
                </li>
              ))}
            </ul>
          </div>
        </AnimatedContent>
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

      {/* Restore the pilot evidence later by uncommenting this section and its import.
      <section
        className="rr-home-section rr-home-evidence"
        id="evidence"
        aria-labelledby="rr-evidence-title"
      >
        <AnimatedContent distance={50} blur={6} duration={0.9}>
          <h2 id="rr-evidence-title">
            It already runs <em>in tests</em>
          </h2>
        </AnimatedContent>
        <HomeBenchmark />
      </section>
      */}
    </>
  );
}
