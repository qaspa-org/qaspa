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

const advantages = [
  { icon: ShieldCheck, title: "Quantum-ready", tone: "cyan", text: "Digital cash built for the quantum era from block one. Designed to protect ownership for generations." },
  { icon: Pickaxe, title: "Fair launch", tone: "lime", text: "Open mining from day one, with zero premine. Everyone can compete for newly mined coins under the same rules." },
  { icon: Layers, title: "Parallel blocks", tone: "lime", text: "A blockDAG makes room for blocks to arrive in parallel, targeting around 10 per second so payments can move fast." },
  { icon: KeyRound, title: "Future Protection", tone: "cyan", text: "Your keys alone authorize spending. Testnet payments use ML-DSA-87, a NIST category 5 post-quantum signature scheme." },
] as const;

export function HomeFeatures(): React.ReactElement {
  return (
    <>
      <section
        className="rr-home-section rr-home-compare"
        id="ownership"
        aria-labelledby="rr-compare-title"
      >
        <h2 id="rr-compare-title" className="sr-only">Quantum signatures: a comparison</h2>
        <div className="quantum-scene">
          <section className="quantum-scene__legacy" aria-labelledby="quantum-legacy-title">
            <h3 id="quantum-legacy-title">Existing popular blockchains</h3>
            <div className="quantum-scene__legacy-body">
              <ul className="quantum-scene__chains" aria-label="Examples of existing blockchains">
                {legacyChains.map(({ name, icon, color }) => <li key={name}>
                  <span aria-hidden="true" className="rr-home-compare__logo" style={{ "--logo": `url(/chains/${icon}.svg)`, "--brand": color } as React.CSSProperties}/>{name}
                </li>)}
                <li className="quantum-scene__others">… and others</li>
              </ul>
              <figure className="quantum-scene__chart">
                <svg viewBox="0 0 340 220" role="img" aria-label="Quantum break illustration">
                  <defs><linearGradient id="quantum-chart-fill" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#ff3652" stopOpacity=".35"/><stop offset="1" stopColor="#ff3652" stopOpacity="0"/></linearGradient></defs>
                  <path d="M0 93 L9 85 18 90 27 77 37 83 47 72 56 78 66 69 76 76 86 87 96 82 106 65 116 57 126 67 136 62 146 76 156 88 166 82 176 91 186 75 196 80 206 70 214 78 220 84 229 122 239 137 249 149 258 165 268 173 279 181 289 184 299 190 310 188 320 195 340 198 L340 220 H0Z" fill="url(#quantum-chart-fill)"/>
                  <path className="quantum-scene__line" pathLength="1" d="M0 93 L9 85 18 90 27 77 37 83 47 72 56 78 66 69 76 76 86 87 96 82 106 65 116 57 126 67 136 62 146 76 156 88 166 82 176 91 186 75 196 80 206 70 214 78 220 84 229 122 239 137 249 149 258 165 268 173 279 181 289 184 299 190 310 188 320 195 340 198"/>
                  <line x1="220" y1="38" x2="220" y2="216" className="quantum-scene__break"/>
                  <circle cx="220" cy="84" r="4" fill="#ff3652"/>
                  <text x="220" y="27" textAnchor="middle" className="quantum-scene__break-label">QUANTUM BREAK</text>
                </svg>
              </figure>
            </div>
            <ul className="quantum-scene__benefits quantum-scene__risks">
              <li><X aria-hidden="true"/>Migration requires active owners</li>
              <li><X aria-hidden="true"/>Inactive wallets may remain exposed</li>
              <li><X aria-hidden="true"/>Not designed for quantum-era threats</li>
            </ul>
          </section>
          <section className="quantum-scene__qaspa" aria-labelledby="quantum-qaspa-title">
            <h3 id="quantum-qaspa-title">Qaspa: ready from the first block</h3>
            <div className="quantum-scene__visual" aria-label="Illustration of a hypothetical future quantum attack deflected by a post-quantum shield" role="img">
              <div className="quantum-scene__figures" aria-hidden="true">
              <img className="quantum-scene__art quantum-scene__reaper" src="/quantum-reaper.webp" width="1536" height="1024" alt="" loading="lazy" decoding="async" fetchPriority="low" />
              <div className="quantum-scene__shield">
                <img className="quantum-scene__art quantum-scene__shield-art" src="/quantum-guard.webp" width="1218" height="1291" alt="" loading="lazy" decoding="async" fetchPriority="low" />
                <LogoMark className="quantum-scene__logo" />
              </div>
              <span className="quantum-scene__impact" aria-hidden="true" />
              <svg className="quantum-scene__flash" viewBox="0 0 1000 560" aria-hidden="true"><path pathLength="1" d="M320 110 Q500 80 650 230" /></svg>
              </div>
            </div>
            <ul className="quantum-scene__benefits">
              <li><Check aria-hidden="true"/>Post-quantum from genesis</li>
              <li><Check aria-hidden="true"/>No legacy keys to migrate</li>
              <li><Check aria-hidden="true"/>No classical signature retrofit</li>
            </ul>
          </section>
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
