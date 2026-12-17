"use client";

import { useEffect, useRef, useState } from "react";
import type { DagGraph } from "../domain/snapshot";
import { KgiProjection } from "../infrastructure/kgi-projection";
import { KgiRenderer, type RendererFrame } from "../kgi/src/renderer";

export type KgiGraphProps = {
  snapshot: DagGraph;
  interactive: boolean;
  clickable?: boolean;
  scale: number;
  offset: number;
  selected: string | null;
  onSelect: (hash: string) => void;
};

// The canvas is owned by React; every visible block, edge, position and tween
// is owned by the imported KGI renderer. No replacement SVG drawing.
export function KgiGraph({ snapshot, interactive, clickable = false, scale, offset, selected, onSelect }: KgiGraphProps) {
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const renderer = useRef<KgiRenderer | null>(null);
  const projection = useRef(new KgiProjection());
  const latest = useRef<RendererFrame | null>(null);
  const select = useRef(onSelect);
  const [unavailable, setUnavailable] = useState(false);

  // Commit phase, not a render-phase mutation; preserve sprite IDs across polls.
  useEffect(() => {
    select.current = onSelect;
    latest.current = {graph:projection.current.project(snapshot), selected, offset, scale};
    renderer.current?.update(latest.current);
  }, [snapshot, selected, offset, scale, onSelect]);

  useEffect(() => {
    const element = host.current, view = canvas.current;
    if (!element || !view) return;
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const isDark = () => document.documentElement.dataset.theme ? document.documentElement.dataset.theme === "dark" : document.documentElement.classList.contains("dark");
    let instance: KgiRenderer;
    try {
      instance = new KgiRenderer(view, interactive, isDark(), hash => select.current(hash), motion.matches, clickable);
    } catch {
      setUnavailable(true);
      return;
    }
    renderer.current = instance;
    setUnavailable(false);
    let visible = false;
    let contextLost = false;
    let disposed = false;
    const active = () => !disposed && visible && !document.hidden && !contextLost;
    const sync = () => instance.setActive(active());
    const resize = () => {
      if (disposed || contextLost) return;
      const {width,height} = element.getBoundingClientRect();
      instance.resize(width,height);
    };
    const observer = new ResizeObserver(resize);
    observer.observe(element);
    const intersection = new IntersectionObserver(entries => {
      visible = entries.some(entry => entry.isIntersecting);
      sync();
    });
    intersection.observe(element);
    const reduce = () => instance.setReducedMotion(motion.matches);
    const themeObserver = new MutationObserver(() => { if (!contextLost && !disposed) instance.setTheme(isDark()); });
    themeObserver.observe(document.documentElement,{attributes:true,attributeFilter:["data-theme","class"]});
    const lost = (event: Event) => {
      event.preventDefault();
      contextLost = true;
      sync();
      setUnavailable(true);
    };
    const restored = () => {
      if (disposed) return;
      contextLost = false;
      try {
        instance.restore();
        instance.setTheme(isDark());
        resize();
        sync();
        setUnavailable(false);
      } catch {
        contextLost = true;
        sync();
      }
    };
    document.addEventListener("visibilitychange",sync);
    motion.addEventListener("change",reduce);
    view.addEventListener("webglcontextlost",lost);
    view.addEventListener("webglcontextrestored",restored);
    if (latest.current) instance.update(latest.current);
    resize();
    return () => {
      disposed = true;
      renderer.current = null;
      observer.disconnect();
      intersection.disconnect();
      themeObserver.disconnect();
      document.removeEventListener("visibilitychange",sync);
      motion.removeEventListener("change",reduce);
      view.removeEventListener("webglcontextlost",lost);
      view.removeEventListener("webglcontextrestored",restored);
      instance.destroy();
    };
  }, [interactive, clickable]);

  return <div ref={host} className="qaspa-kgi">
    <canvas ref={canvas} data-testid="dag-graph" role="img"
      aria-label="Live BlockDAG"
      style={{visibility:unavailable?"hidden":"visible"}} />
    {unavailable && <p role="status" className="qaspa-kgi__fallback">Graph rendering unavailable on this device</p>}
  </div>;
}
