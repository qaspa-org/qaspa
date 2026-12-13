// KGI TimelineContainer zigzag layout, also used in Qaspa's Flutter DAG layout.
// Adapted from ISC-licensed kaspa-graph-inspector 85da9f7227a49a34fa856cc02acaf79cb31dec87.
// See ../../../vendor/kgi-layout/LICENSE (landing root).
import type { DagBlock } from "./snapshot";
export type Point = { x: number; y: number; block: DagBlock };
export type DagLayout = { points: Point[]; edges: { from: Point; to: Point }[]; width: number; height: number; minX: number; minY: number };
const blockSize = 34;
const stepX = 66;
const stepY = 52;
export function centeredIndex(index: number, size: number): number {
  if (index === 0 && size % 2 === 1) return 0;
  const offset = index * 2 + (size - index - 1) % 2;
  return Math.ceil(offset / 2) * (offset % 2 === 1 ? 1 : -1) * (size % 2 === 0 ? 1 : -1) / 2;
}
export function layoutDag(blocks: readonly DagBlock[]): DagLayout {
  const groups = new Map<string, DagBlock[]>();
  for (const b of blocks) {
    const group = groups.get(b.daaScore) ?? [];
    group.push(b);
    groups.set(b.daaScore, group);
  }
  const scores = [...groups.keys()].sort((a,b) => BigInt(a) < BigInt(b) ? -1 : BigInt(a) > BigInt(b) ? 1 : 0);
  const points: Point[] = [];
  const positions = new Map<string, Point>();
  scores.forEach((score, col) => {
    const group = groups.get(score)!.sort((a,b) => a.hash.localeCompare(b.hash));
    group.forEach((block, i) => {
      const point = { x: col * stepX, y: centeredIndex(i, group.length) * stepY, block };
      points.push(point); positions.set(block.hash, point);
    });
  });
  const edges = points.flatMap(to => to.block.parents.flatMap(hash => {
    const from = positions.get(hash);
    return from ? [{ from, to }] : [];
  }));
  const padding = blockSize + 12;
  const minX = -padding;
  const maxX = (scores.length - 1) * stepX + padding;
  const minY = Math.min(-130, ...points.map(p => p.y - padding));
  const maxY = Math.max(130, ...points.map(p => p.y + padding));
  return { points, edges, minX, minY, width: Math.max(260, maxX - minX), height: maxY - minY };
}
