"use client";
import { useMemo } from "react";
import { layoutDag } from "../domain/layout";
import type { DagSnapshot } from "../domain/snapshot";
export type Camera = { zoom: number; x: number; y: number };
export const initialCamera: Camera = { zoom: 1, x: 0, y: 0 };
export function DagGraph({ snapshot, interactive, camera, selected, onSelect }: {
  snapshot: DagSnapshot; interactive: boolean; camera: Camera; selected: string | null; onSelect: (hash: string) => void;
}) {
  const layout = useMemo(() => layoutDag(snapshot.blocks), [snapshot.blocks]);
  const width = Math.min(layout.width, interactive ? 1150 : 850) / camera.zoom;
  const height = Math.max(layout.height, interactive ? 320 : 270) / camera.zoom;
  const right = layout.minX + layout.width;
  const x = Math.max(layout.minX - width * .2, Math.min(right - width * .2, right - width + camera.x));
  const y = (layout.minY + layout.height / 2) - height / 2 + camera.y;
  return (
    <svg className="qaspa-dag__svg" data-testid="dag-graph" viewBox={`${x} ${y} ${width} ${height}`} role={interactive ? "group" : "img"} aria-label="Recent Qaspa DevNet blocks and their direct parent relationships">
      {layout.edges.map(({ from, to }) => (
        <path key={from.block.hash + to.block.hash} data-parent={from.block.hash} data-child={to.block.hash}
          d={`M ${from.x} ${from.y} C ${(from.x + to.x)/2} ${from.y}, ${(from.x + to.x)/2} ${to.y}, ${to.x} ${to.y}`} className="qaspa-dag__edge" />
      ))}
      {layout.points.map(({ x: px, y: py, block }) => (
        <g key={block.hash} transform={`translate(${px} ${py})`} data-block-hash={block.hash} data-selected={selected === block.hash || undefined}
          className="qaspa-dag__node" role={interactive ? "button" : undefined} tabIndex={interactive ? 0 : undefined}
          aria-label={interactive ? "Inspect block " + block.hash : undefined}
          onClick={interactive ? () => onSelect(block.hash) : undefined}
          onKeyDown={interactive ? e => { if(e.key === "Enter" || e.key === " "){ e.preventDefault(); onSelect(block.hash); } } : undefined}>
          <rect x={-17} y={-17} width={34} height={34} rx={6} />
          <text textAnchor="middle" y={3}>{block.hash.slice(-4).toUpperCase()}</text>
        </g>
      ))}
    </svg>
  );
}
