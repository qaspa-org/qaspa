"use client";

import { useEffect, useState } from "react";
import { ArrowUpRight } from "lucide-react";
import { HomeCountUp, type HomeMotionPhase } from "./home-count-up";
import { docsUrl } from "../../../site-identity/public";

const metrics = [
  {
    key: "blocks", tone: "cyan", value: 1.5, decimals: 1, suffix: "M+",
    label: "Real PoW blocks",
    first: ["Full-depth recovery run", "1,512,200"],
    second: ["Fresh-peer sync and recovered reward spend", "PASS"],
    delayMs: 0,
  },
  {
    key: "nodes", tone: "lime", value: 3, decimals: 0, suffix: "",
    label: "Nodes in the default pilot",
    first: ["Competing software miners", "2"],
    second: ["Persistent restart and recovery", "Qualified"],
    delayMs: 350,
  },
] as const;

export function HomeBenchmark(): React.ReactElement {
  const [phase, setPhase] = useState<HomeMotionPhase>("static");
  const [root, setRoot] = useState<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!root || !("IntersectionObserver" in window)) return;
    if (
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    )
      return;

    setPhase("armed");
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        observer.disconnect();
        setPhase("playing");
      },
      { threshold: 0.4 },
    );
    observer.observe(root);
    return () => observer.disconnect();
  }, [root]);

  return (
    <div className="rr-home-benchmark" data-phase={phase} ref={setRoot}>
      <p className="rr-home-benchmark__context">
        Engineering evidence · Controlled software pilot · December 2026
      </p>
      <div className="rr-home-benchmark__grid">
        {metrics.map((metric) => (
          <div
            key={metric.key}
            className="rr-home-benchmark__metric"
            data-tone={metric.tone}
            style={
              { "--rr-delay": `${metric.delayMs}ms` } as React.CSSProperties
            }
          >
            <div className="rr-home-benchmark__value">
              <HomeCountUp
                value={metric.value}
                decimals={metric.decimals}
                suffix={metric.suffix}
                phase={phase}
                delayMs={metric.delayMs}
              />
            </div>
            <strong>{metric.label}</strong>
            <div className="rr-home-benchmark__row">
              <span>{metric.first[0]}</span><b>{metric.first[1]}</b>
            </div>
            <div className="rr-home-benchmark__row">
              <span>{metric.second[0]}</span><b>{metric.second[1]}</b>
            </div>
            <div className="qaspa-evidence-rule" aria-hidden="true" /> 
          </div>
        ))}
      </div>
      <p className="rr-home-benchmark__caption">
        Controlled-profile results, not public-network performance or live telemetry.
      </p>
      <p className="rr-home-benchmark__note">
        <a
          href={`${`${docsUrl}/STATUS.md#closed-shared-pilot--integration-receipt`}#benchmark`}
          target="_blank"
          rel="noopener noreferrer"
        >
          Read the qualification receipt{" "}
          <ArrowUpRight size={13} aria-hidden="true" />
        </a>
        <span>
          Full-depth recovery, pruning, fresh-peer sync and recovered-reward spend were qualified on controlled software profiles. Public network, physical ASIC and throughput evidence are separate.
        </span>
      </p>
    </div>
  );
}
