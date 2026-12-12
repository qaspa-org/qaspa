"use client";

import { useEffect, useState } from "react";
import dynamic from "next/dynamic";

// WebGL background: keep it out of the server render and the critical bundle.
const GhostFibers = dynamic(
  () => import("../../../../../vendor/react-bits/ghost-fibers"),
  {
    ssr: false,
  },
);

function readLightTheme(): boolean {
  return document.documentElement.dataset.theme === "light";
}

export function HomeHeroBackdrop(): React.ReactElement {
  const [lightMode, setLightMode] = useState(false);
  const [reducedMotion, setReducedMotion] = useState(true);

  useEffect(() => {
    setLightMode(readLightTheme());
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const syncMotion = () => setReducedMotion(media.matches);
    syncMotion();
    media.addEventListener("change", syncMotion);
    const observer = new MutationObserver(() => setLightMode(readLightTheme()));
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    return () => { observer.disconnect(); media.removeEventListener("change", syncMotion); };
  }, []);

  return (
    <div aria-hidden="true" className="rr-home-hero__squares">
      {!reducedMotion && <GhostFibers
        glowColor={lightMode ? "#12a3c9" : "#4fd8f5"}
        lineColor={lightMode ? "#12a3c9" : "#4fd8f5"}
        secondaryColor={lightMode ? "#6a9a1f" : "#c9ff7d"}
        lightMode={lightMode}
        vignette={0}
        spread={1.8}
        scale={1.35}
        mouseInteraction={false}
        pulseOnClick={false}
      />}
    </div>
  );
}
