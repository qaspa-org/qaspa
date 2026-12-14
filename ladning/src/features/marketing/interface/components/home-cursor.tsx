"use client";

import { useEffect, useState } from "react";
import dynamic from "next/dynamic";

// WebGL cursor swarm: client-only and kept out of the critical bundle.
const SwarmCursor = dynamic(
  () => import("../../../../../vendor/react-bits/swarm-cursor"),
  { ssr: false },
);

export function HomeCursor(): React.ReactElement | null {
  const [active, setActive] = useState(false);
  const [lightMode, setLightMode] = useState(false);

  useEffect(() => {
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const finePointer = window.matchMedia("(hover: hover) and (pointer: fine)");
    const sync = () => setActive(!motion.matches && finePointer.matches);
    const readTheme = () => setLightMode(document.documentElement.dataset.theme === "light");
    sync();
    readTheme();
    motion.addEventListener("change", sync);
    finePointer.addEventListener("change", sync);
    const observer = new MutationObserver(readTheme);
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    return () => {
      motion.removeEventListener("change", sync);
      finePointer.removeEventListener("change", sync);
      observer.disconnect();
    };
  }, []);

  if (!active) return null;
  return (
    <div aria-hidden="true" className="pointer-events-none fixed inset-0 z-50">
      <SwarmCursor
        count={140}
        size={1.8}
        spread={45}
        trail={0.3}
        swirl={0.3}
        wander={0.2}
        color={lightMode ? "#12a3c9" : "#4fd8f5"}
        accentColor={lightMode ? "#6a9a1f" : "#c9ff7d"}
        lightMode={lightMode}
        targetScope="#content"
        clickEffect="none"
        idle="hide"
      />
    </div>
  );
}
