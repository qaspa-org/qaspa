import {
  ArrowRight,
  ArrowUpRight,
  Wallet,
  Eye,
  Pickaxe,
  Send,
  Shield,
  GitBranch,
} from "lucide-react";
import { HomeScreenshotCarousel } from "./home-screenshot-carousel";
import { HomeBenchmark } from "./home-benchmark";
import { repoUrl, docsUrl } from "../../../site-identity/public";

const workflow = [
  {
    icon: Pickaxe,
    number: "01",
    title: "Mine",
    description: "Open proof-of-work participation is the basis of the intended fair launch.",
  },
  {
    icon: Wallet,
    number: "02",
    title: "Own",
    description: "Post-quantum spending and owner-controlled wallet recovery are designed into the payment lifecycle.",
  },
  {
    icon: Send,
    number: "03",
    title: "Pay",
    description: "Parallel blocks form a ledger designed for fast everyday payments.",
  },
] as const;

export function HomeFeatures(): React.ReactElement {
  return (
    <>
      <section
        className="rr-home-section rr-home-engine rr-home-motion"
        id="ownership"
        aria-labelledby="rr-engine-title"
      >
        <div className="rr-home-engine__intro">
          <div className="rr-home-engine__copy">
            <h2 id="rr-engine-title">
              Ownership is the foundation
              <br />
              <em>No inherited migration debt</em>
            </h2>
            <p>
              A balance you cannot spend is not financial sovereignty. Qaspa is designed to begin with post-quantum ownership, without inherited classical balances or an initial wallet migration deadline.
            </p>
            <a className="rr-home-hosting__link" href={`${docsUrl}/research/LEGACY_L1_PQ_TRANSITION_ECONOMICS_2026-12-11.md`}>Read the ownership thesis <ArrowUpRight size={15} aria-hidden="true" /></a>
          </div>
        </div>
        <HomeBenchmark />
      </section>

      <section
        className="rr-home-section rr-home-insights rr-home-motion"
        id="protocol"
        aria-labelledby="rr-insights-title"
      >
        <header className="rr-home-insights__heading">
          <h2 id="rr-insights-title">
            A monetary architecture
            <br />
            <em>Built to last</em>
          </h2>
          <p>
            A Rust blockDAG foundation, standardized post-quantum signatures, owner-controlled custody and an explicit path to optional receiver privacy.
          </p>
        </header>
        <HomeScreenshotCarousel />
      </section>

      <section
        className="rr-home-section rr-home-workflow rr-home-motion"
        id="how-it-works"
        aria-labelledby="rr-workflow-title"
      >
        <header className="rr-home-workflow__heading">
          <h2 id="rr-workflow-title">
            From genesis to <em>everyday payments</em>
          </h2>
          <p>One monetary lifecycle, designed around the owner.</p>
        </header>
        <ol className="rr-home-workflow__steps">
          {workflow.map(({ icon: Icon, number, title, description }) => (
            <li key={number} className="rr-home-workflow__step">
              <div className="rr-home-workflow__step-top">
                <span>{number}</span>
                <Icon size={24} aria-hidden="true" />
              </div>
              <h3>{title}</h3>
              <p>{description}</p>
            </li>
          ))}
        </ol>
        <p className="rr-home-section-note">
          The public network and final release parameters are undergoing qualification. Controlled test-network evidence is available in the roadmap.
        </p>
      </section>

      <section
        className="rr-home-section rr-home-hosting rr-home-motion"
        id="roadmap"
        aria-labelledby="rr-hosting-title"
      >
        <header className="rr-home-hosting__heading">
          <h2 id="rr-hosting-title">
            Transparent by default
            <br />
            <em>Private by choice</em>
          </h2>
        </header>
        <div className="rr-home-hosting__grid">
          <article className="rr-home-hosting__card rr-home-hosting__card--hosted">
            <div className="rr-home-hosting__card-head">
              <span className="rr-home-hosting__card-icon">
                <Shield size={24} aria-hidden="true" />
              </span>
              <h3>Transparent PQ payments</h3>
              <small>STAGE B · FIRST</small>
            </div>
            <p>
              A fresh monetary history with a shared post-quantum payment, change and mining-reward contract. Self-custody and recoverability come first.
            </p>
            <a href={`${docsUrl}/QASPA_MVP.md`} className="rr-home-hosting__link">
              Explore Stage B <ArrowRight size={17} aria-hidden="true" />
            </a>
          </article>
          <article className="rr-home-hosting__card rr-home-hosting__card--self">
            <div className="rr-home-hosting__card-head">
              <span className="rr-home-hosting__card-icon">
                <Eye size={24} aria-hidden="true" />
              </span>
              <h3>Optional receiver privacy</h3>
              <small>STAGE A · LATER</small>
            </div>
            <p>
              One-time post-quantum receiving invoices on the same chain, designed to work with the released Stage B rules. Amounts remain public.
            </p>
            <a
              href={`${docsUrl}/UPGRADE_COMPATIBILITY.md`}
              target="_blank"
              rel="noopener noreferrer"
              className="rr-home-hosting__link"
            >
              Explore Stage A <ArrowUpRight size={17} aria-hidden="true" />
            </a>
          </article>
        </div>
        <div className="rr-home-hosting__source">
          <GitBranch size={18} aria-hidden="true" />
          <span>Open source, independently verifiable rules.</span>
          <a
            href={repoUrl}
            target="_blank"
            rel="noopener noreferrer"
          >
            View repository <ArrowUpRight size={15} aria-hidden="true" />
          </a>
        </div>
      </section>
    </>
  );
}
