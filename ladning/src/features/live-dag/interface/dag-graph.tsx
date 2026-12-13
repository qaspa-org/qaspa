"use client";
import { useEffect, useMemo, useRef, useState } from "react";
import { layoutDag } from "../domain/layout";
import type { DagSnapshot } from "../domain/snapshot";
export type Camera = { zoom: number; x: number; y: number };
export const initialCamera: Camera = { zoom: 1, x: 0, y: 0 };
function axisStart(min: number, extent: number, span: number, offset: number, alignEnd = false): number {
  if (span >= extent) return min + (extent - span) / 2;
  const initial = alignEnd ? min + extent - span : min + (extent - span) / 2;
  return Math.max(min, Math.min(min + extent - span, initial + offset));
}
export function DagGraph({ snapshot, interactive, camera, selected, onSelect }: {
  snapshot: DagSnapshot; interactive: boolean; camera: Camera; selected: string | null; onSelect: (hash: string) => void;
}) {
  const layout = useMemo(() => layoutDag(snapshot.blocks), [snapshot.blocks]);
  const svg = useRef<SVGSVGElement>(null);
  const [viewport, setViewport] = useState({ width: 850, height: 280 });
  useEffect(() => {
    const element = svg.current;
    if (!element) return;
    const measure = () => {
      const { width, height } = element.getBoundingClientRect();
      if (width > 0 && height > 0) setViewport(previous =>
        previous.width === width && previous.height === height ? previous : { width, height });
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  // Keep blocks readable on narrow screens, not shrunk to fit the entire window.
  const scale = camera.zoom * (interactive && viewport.width <= 640 ? 1.3 : 1);
  const width = viewport.width / scale;
  const height = viewport.height / scale;
  const x = axisStart(layout.minX, layout.width, width, camera.x, true);
  const y = axisStart(layout.minY, layout.height, height, camera.y);
  const isVisible = (px: number, py: number) =>
    px + 17 >= x && px - 17 <= x + width && py + 17 >= y && py - 17 <= y + height;
  return (
    <svg ref={svg} className="qaspa-dag__svg" data-testid="dag-graph" data-viewport-width={viewport.width} data-viewport-height={viewport.height} viewBox={`${x} ${y} ${width} ${height}`} role={interactive ? "group" : "img"} aria-label="Recent Qaspa DevNet blocks and their direct parent relationships">
      {layout.edges.map(({ from, to }) => (
        <path key={from.block.hash + to.block.hash} data-parent={from.block.hash} data-child={to.block.hash}
          d={`M ${from.x} ${from.y} C ${(from.x + to.x)/2} ${from.y}, ${(from.x + to.x)/2} ${to.y}, ${to.x} ${to.y}`} className="qaspa-dag__edge" />
      ))}
      {layout.points.map(({ x: px, y: py, block }) => (
        <g key={block.hash} transform={`translate(${px} ${py})`} data-block-hash={block.hash} data-selected={selected === block.hash || undefined} data-visible={isVisible(px,py)}
          className="qaspa-dag__node" role={interactive && isVisible(px,py) ? "button" : undefined} tabIndex={interactive && isVisible(px,py) ? 0 : undefined}
          aria-label={interactive && isVisible(px,py) ? "Inspect block " + block.hash : undefined}
          aria-hidden={!isVisible(px,py) || undefined}
          onClick={interactive ? () => onSelect(block.hash) : undefined}
          onKeyDown={interactive ? e => { if(e.key === "Enter" || e.key === " "){ e.preventDefault(); onSelect(block.hash); } } : undefined}>
          <rect x={-17} y={-17} width={34} height={34} rx={6} />
          <text textAnchor="middle" y={3}>{block.hash.slice(-4).toUpperCase()}</text>
        </g>
      ))}
    </svg>
  );
}
