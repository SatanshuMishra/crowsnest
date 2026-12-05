import type { Point } from "./types";

export const HUB = 17;
export const INNER = 44;
export const OUTER = 118;
export const ICON_R = 80;
export const REACH = OUTER + 70;
export const GAP = 1.4;
export const BEAD = 18;
export const MAX_ITEMS = 8;
export const EDGE_ROOM = OUTER + 12;
export const CAPTION_ROOM = 22;
export const DRAG_SLOP = 6;
export const BRANCH_DEPTH = ICON_R + 6;

export interface Viewport {
  width: number;
  height: number;
}

export type RadialHover =
  | { kind: "hub"; distance: number }
  | { kind: "item"; index: number; distance: number; angle: number };

export interface RingPlacement {
  centre: Point;
  from: Point | null;
}

const RADIANS = Math.PI / 180;

export function polar(radius: number, degrees: number): Point {
  return [Math.cos(degrees * RADIANS) * radius, Math.sin(degrees * RADIANS) * radius];
}

export function itemAngles(count: number): number[] {
  if (count === 2) return [180, 0];
  if (count === 3) return [-90, 30, 150];
  return Array.from({ length: count }, (_, index) => -90 + (index * 360) / count);
}

export function wedgeSpan(count: number): number {
  if (count === 2) return 180;
  if (count === 3) return 120;
  return 360 / count;
}

const pair = ([x, y]: Point): string => `${x} ${y}`;

export function wedgePath(centre: number, span: number): string {
  const start = centre - span / 2 + GAP;
  const end = centre + span / 2 - GAP;
  const large = end - start > 180 ? 1 : 0;
  const outerStart = polar(OUTER, start);
  const outerEnd = polar(OUTER, end);
  const innerEnd = polar(INNER, end);
  const innerStart = polar(INNER, start);
  return `M${pair(outerStart)}A${OUTER} ${OUTER} 0 ${large} 1 ${pair(outerEnd)}L${pair(innerEnd)}A${INNER} ${INNER} 0 ${large} 0 ${pair(innerStart)}Z`;
}

export function branchMarkPath(angle: number): string {
  return `M${pair(polar(OUTER - 5, angle - 3))}L${pair(polar(OUTER - 1.5, angle))}L${pair(polar(OUTER - 5, angle + 3))}`;
}

export function notchPath(angle: number): string {
  const radius = HUB + 5;
  return `M${pair(polar(radius, angle - 22))}A${radius} ${radius} 0 0 1 ${pair(polar(radius, angle + 22))}`;
}

export function clampCentre([x, y]: Point, viewport: Viewport): Point {
  const clampAxis = (value: number, high: number): number => Math.min(Math.max(value, EDGE_ROOM), high);
  return [clampAxis(x, viewport.width - EDGE_ROOM), clampAxis(y, viewport.height - EDGE_ROOM - CAPTION_ROOM)];
}

export function hoverAt(centre: Point, count: number, [x, y]: Point): RadialHover | null {
  const dx = x - centre[0];
  const dy = y - centre[1];
  const distance = Math.hypot(dx, dy);
  if (distance <= HUB + 3) return { kind: "hub", distance };
  if (distance > REACH || count === 0) return null;
  const angle = Math.atan2(dy, dx) / RADIANS;
  const nearest = itemAngles(count).reduce(
    (best, spot, index) => {
      const delta = Math.abs(((angle - spot + 540) % 360) - 180);
      return delta < best.delta ? { index, delta } : best;
    },
    { index: 0, delta: Number.POSITIVE_INFINITY },
  );
  return { kind: "item", index: nearest.index, distance, angle };
}

export function ringPositions(rings: readonly RingPlacement[], viewport: Viewport): Point[] {
  const last = rings.length - 1;
  return rings.reduceRight<Point[]>((placed, ring, index) => {
    if (index === last) return [ring.centre];
    const child = rings[index + 1];
    const next = placed[0];
    if (!child || !next) return [ring.centre, ...placed];
    const toward = child.from ?? child.centre;
    const dx = toward[0] - ring.centre[0];
    const dy = toward[1] - ring.centre[1];
    const length = Math.hypot(dx, dy) || 1;
    const reach = (index + 1 === last ? OUTER : BEAD) + BEAD + 16;
    const x = Math.min(Math.max(next[0] - (dx / length) * reach, BEAD + 6), viewport.width - BEAD - 6);
    const y = Math.min(Math.max(next[1] - (dy / length) * reach, BEAD + 6), viewport.height - BEAD - 6);
    return [[x, y], ...placed];
  }, []);
}

export function captionAbove(positions: readonly Point[], viewport: Viewport): boolean {
  const top = positions.at(-1);
  if (!top) return false;
  const parent = positions.at(-2);
  const trailBelow = parent !== undefined && parent[1] > top[1] + 20;
  return trailBelow || top[1] > viewport.height - OUTER - 40;
}
