"use client";

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import RubberSegment from "../../../../../vendor/react-bits/rubber-segment";

const items = [
  { value: "ownership", label: "Ownership" },
  { value: "protocol", label: "Protocol" },
  { value: "evidence", label: "Evidence" },
  { value: "faq", label: "FAQ" },
] as const;

function Nav({ size, className }: { size: "sm" | "md"; className?: string }): React.ReactElement {
  // null until the first scroll-position read, so the pill never flashes on the
  // wrong item (or all of them) before landing on the real one.
  const [active, setActive] = useState<string | null>(null);

  // Sections that are in page order; the active one is the last whose top has
  // passed the reading line. Clicks lock the highlight until the scroll settles
  // so the pill moves once instead of hopping through every section in between.
  const lockUntil = useRef(0);

  useLayoutEffect(() => {
    let frame = 0;
    const update = () => {
      frame = 0;
      if (performance.now() < lockUntil.current) return;
      const line = window.innerHeight * 0.6;
      let current: string = items[0].value;
      for (const item of items) {
        const el = document.getElementById(item.value);
        if (el && el.getBoundingClientRect().top <= line) current = item.value;
      }
      setActive(current);
    };
    const onScroll = () => {
      if (!frame) frame = requestAnimationFrame(update);
    };
    update();
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("resize", onScroll);
    return () => {
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onScroll);
      if (frame) cancelAnimationFrame(frame);
    };
  }, []);

  if (active === null) return <div aria-hidden="true" className={size === "md" ? "h-9" : "h-7"} />;

  return (
    <RubberSegment
      className={className}
      aria-label="Page sections"
      items={[...items]}
      value={active}
      size={size}
      radius={12}
      trackColor="rgba(79, 216, 245, 0.08)"
      thumbColor="#c9ff7d"
      textColor="#cfeaf2"
      activeTextColor="#08121c"
      onChange={(value) => {
        setActive(value);
        lockUntil.current = performance.now() + 900;
        document.getElementById(value)?.scrollIntoView({ behavior: "smooth", block: "start" });
      }}
    />
  );
}

export function PrimaryNav(): React.ReactElement {
  return <nav aria-label="Primary navigation" className="qaspa-nav relative flex items-center"><Nav size="md" /></nav>;
}

export function CompactPrimaryNav(): React.ReactElement {
  return <nav aria-label="Mobile navigation" className="qaspa-nav flex justify-center border-t border-cyan-200/10 px-2 py-2 lg:hidden"><Nav size="sm" /></nav>;
}
