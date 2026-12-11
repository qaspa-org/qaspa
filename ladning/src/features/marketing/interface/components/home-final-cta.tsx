import { LockKeyhole } from "lucide-react";
import { HomeCtaCluster } from "./home-cta-cluster";

export function HomeFinalCta(): React.ReactElement {
  return (
    <section
      aria-labelledby="home-final-title"
      className="mx-auto w-[calc(100%-2rem)] max-w-7xl sm:w-[calc(100%-3rem)]"
    >
      <div className="rr-reveal relative isolate overflow-hidden rounded-[1.8rem] border border-fuchsia-400/25 bg-[linear-gradient(120deg,rgba(217,70,239,0.1),rgba(0,240,255,0.07),rgba(163,230,53,0.09))] px-6 py-12 text-center shadow-[inset_0_1px_0_rgba(255,255,255,0.08),0_0_90px_-50px_rgba(217,70,239,0.9)] sm:px-10">
        <div
          aria-hidden="true"
          className="home-final-cta__line pointer-events-none absolute inset-x-0 top-0 h-px bg-gradient-to-r from-transparent via-fuchsia-200/70 to-transparent"
        />

        <p className="inline-flex items-center gap-3 font-mono text-xs font-semibold uppercase tracking-[0.22em] text-cyan-300">
          BUILD ///
        </p>
        <h2
          id="home-final-title"
          className="mx-auto mt-4 max-w-2xl text-3xl font-semibold leading-tight tracking-tight text-cyan-50 sm:text-4xl"
        >
          Build the <span className="text-lime-300">future of money</span>
        </h2>
        <p className="mx-auto mt-4 max-w-xl text-base leading-7 text-slate-300">
          Explore the protocol, run controlled pilots and help build the next generation of digital cash.
        </p>

        <HomeCtaCluster className="mt-7 justify-center" primaryHref="https://github.com/qaspa-org/qaspa" primaryLabel="Explore source" secondaryHref="https://github.com/qaspa-org/qaspa/tree/master/docs/product/research" secondaryLabel="Research library" />

        <p className="mx-auto mt-6 inline-flex max-w-full items-center gap-2 text-xs leading-5 text-slate-400">
          <LockKeyhole
            aria-hidden="true"
            className="size-4 shrink-0 text-lime-300"
          />
          Open source · Independent monetary history · Ownership first
        </p>
      </div>
    </section>
  );
}
