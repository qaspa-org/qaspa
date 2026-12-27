"use client";

import { Fragment, useEffect, useRef, useState } from "react";
import { docsSiteUrl } from "../../../site-identity/public";

const items = [
  { value: "live-blockdag", label: "Live network" },
  { value: "ownership", label: "Ownership" },
  { value: "protocol", label: "Protocol" },
  { value: "faq", label: "FAQ" },
] as const;

// Real fragment links work with no JS, assistive activation, copied links and
// modifier-clicks. The visual selection is only presentation.
function Nav({ size }: { size: "sm" | "md" }): React.ReactElement {
  const [active, setActive] = useState<string | null>(null);
  const lockUntil = useRef(0);
  const track = useRef<HTMLDivElement>(null);
  const [pill, setPill] = useState<{ left: number; top: number; width: number; height: number } | null>(null);
  useEffect(() => {
    let frame = 0;
    let settle: ReturnType<typeof setTimeout> | undefined;
    const update = () => {
      frame = 0;
      clearTimeout(settle);
      const remaining = lockUntil.current - performance.now();
      if (remaining > 0) {
        settle = setTimeout(update, remaining);
        return;
      }
      const line = window.innerHeight * 0.6;
      let current: string | null = null;
      let nearest = -Infinity;
      for (const item of items) {
        const element = document.getElementById(item.value);
        const top = element?.getBoundingClientRect().top;
        if (top !== undefined && top <= line && top > nearest) { current = item.value; nearest = top; }
      }
      setActive(current);
    };
    const schedule = () => { if (!frame) frame = requestAnimationFrame(update); };
    update();
    window.addEventListener("scroll", schedule, { passive: true });
    window.addEventListener("resize", schedule);
    window.addEventListener("hashchange", schedule);
    return () => {
      clearTimeout(settle);
      cancelAnimationFrame(frame);
      window.removeEventListener("scroll", schedule);
      window.removeEventListener("resize", schedule);
      window.removeEventListener("hashchange", schedule);
    };
  }, []);
  useEffect(() => {
    const updatePill = () => {
      const container = track.current;
      const link = container?.querySelector<HTMLElement>('a[aria-current="location"]');
      if (!container || !link) { setPill(null); return; }
      setPill({ left: link.offsetLeft, top: link.offsetTop, width: link.offsetWidth, height: link.offsetHeight });
    };
    updatePill();
    const observer = new ResizeObserver(updatePill);
    if (track.current) observer.observe(track.current);
    window.addEventListener("resize", updatePill);
    return () => { observer.disconnect(); window.removeEventListener("resize", updatePill); };
  }, [active]);
  return <div ref={track} className="qaspa-nav__links" data-size={size}>
    <span className="qaspa-nav__pill" aria-hidden="true" style={pill ? { transform: `translate(${pill.left}px, ${pill.top}px)`, width: pill.width, height: pill.height, opacity: 1 } : undefined}/>
    {items.map(({value,label}) => <Fragment key={value}><a href={"#" + value}
      aria-current={active === value ? "location" : undefined}
      onClick={event => {
        if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) return;
        setActive(value);
        lockUntil.current = performance.now() + 900;
      }}>{label}</a>{value === "live-blockdag" && <a href={docsSiteUrl}>Documentation</a>}</Fragment>)}
  </div>;
}

export function PrimaryNav(): React.ReactElement {
  return <nav aria-label="Primary navigation" className="qaspa-nav relative flex items-center"><Nav size="md" /></nav>;
}
export function CompactPrimaryNav(): React.ReactElement {
  return <nav aria-label="Mobile navigation" className="qaspa-nav flex justify-center border-t border-cyan-200/10 px-2 py-2 lg:hidden"><Nav size="sm" /></nav>;
}
