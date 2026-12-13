"use client";

import { useEffect, useState } from "react";
import { ArrowUpRight } from "lucide-react";
import { HomeCountUp, type HomeMotionPhase } from "./home-count-up";
import { docsUrl } from "../../../site-identity/public";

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
      <div className="rr-home-benchmark__grid">
        <div className="rr-home-benchmark__metric" data-tone="cyan">
          <div className="rr-home-benchmark__value">
            <HomeCountUp value={1.5} decimals={1} suffix="M+" phase={phase} delayMs={0} />
          </div>
          <strong>Blocks mined</strong>
          <span className="rr-home-benchmark__exact">1,512,200 real proof-of-work blocks</span>
        </div>
        <div className="rr-home-benchmark__metric" data-tone="lime">
          <div className="rr-home-benchmark__value">PASS</div>
          <strong>Recovery test</strong>
          <span className="rr-home-benchmark__exact">A new node syncs and mined coins are spent</span>
        </div>
      </div>
      <p className="rr-home-benchmark__caption">
        Controlled test, December 2026. Not a public network.{" "}
        <a
          href={`${docsUrl}/STATUS.md#closed-shared-pilot--integration-receipt`}
          target="_blank"
          rel="noopener noreferrer"
        >
          Read the report <ArrowUpRight size={13} aria-hidden="true" />
        </a>
      </p>
    </div>
  );
}
