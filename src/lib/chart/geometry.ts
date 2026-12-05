import type { ChartMap, Point } from "./types";

export const MAP_METRES_PER_SECOND_PER_KNOT = 2.675;
export const DEFAULT_KNOTS = 33;
export const GRID_ROWS = "ABCDEFGHIJ";

export interface Bounds {
  x: number;
  y: number;
  w: number;
  h: number;
}

export const uid = (prefix = "e"): string =>
  `${prefix}${Date.now().toString(36)}${Math.random().toString(36).slice(2, 7)}`;

export const clamp = (value: number, low: number, high: number): number => Math.min(high, Math.max(low, value));

export const distance = (a: Point, b: Point): number => Math.hypot(b[0] - a[0], b[1] - a[1]);

export const lerp = (a: number, b: number, t: number): number => a + (b - a) * t;

export const lerpPoint = (a: Point, b: Point, t: number): Point => [lerp(a[0], b[0], t), lerp(a[1], b[1], t)];

export function formatKm(km: number): string {
  if (km < 1) return `${Math.round(km * 1000)} m`;
  return `${km < 10 ? km.toFixed(2) : km.toFixed(1)} km`;
}

export function travelSeconds(km: number, knots: number): number {
  return knots > 0 ? (km * 1000) / (knots * MAP_METRES_PER_SECOND_PER_KNOT) : 0;
}

export function formatDuration(seconds: number): string {
  const whole = Math.round(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

export function bearing(a: Point, b: Point): number {
  const degrees = (Math.atan2(b[0] - a[0], -(b[1] - a[1])) * 180) / Math.PI;
  return (degrees + 360) % 360;
}

export function snapToAngle(origin: Point, point: Point, stepDegrees = 15): Point {
  const length = distance(origin, point);
  const step = (stepDegrees * Math.PI) / 180;
  const angle = Math.round(Math.atan2(point[1] - origin[1], point[0] - origin[0]) / step) * step;
  return [origin[0] + Math.cos(angle) * length, origin[1] + Math.sin(angle) * length];
}

export function playableOrigin(map: Pick<ChartMap, "imageKm" | "km">): number {
  return (map.imageKm - map.km) / 2;
}

export function gridSquare(map: Pick<ChartMap, "imageKm" | "km">, point: Point): string | null {
  const origin = playableOrigin(map);
  const cell = map.km / 10;
  const column = Math.floor((point[0] - origin) / cell);
  const row = Math.floor((point[1] - origin) / cell);
  if (column < 0 || column > 9 || row < 0 || row > 9) return null;
  return `${GRID_ROWS.charAt(row)}${column + 1}`;
}

interface CubicSegment {
  start: Point;
  c1: Point;
  c2: Point;
  end: Point;
}

function cubicSegments(points: readonly Point[]): CubicSegment[] {
  return points.slice(0, -1).map((p1, index) => {
    const p0 = points[index - 1] ?? p1;
    const p2 = points[index + 1] ?? p1;
    const p3 = points[index + 2] ?? p2;
    return {
      start: p1,
      c1: [p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6],
      c2: [p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6],
      end: p2,
    };
  });
}

export function smoothPath(points: readonly Point[]): string {
  const [first, second] = points;
  if (!first || !second) return "";
  if (points.length === 2) return `M${first[0]} ${first[1]}L${second[0]} ${second[1]}`;
  const curves = cubicSegments(points).map(
    ({ c1, c2, end }) => `C${c1[0]} ${c1[1]} ${c2[0]} ${c2[1]} ${end[0]} ${end[1]}`,
  );
  return `M${first[0]} ${first[1]}${curves.join("")}`;
}

function cubicAt(segment: CubicSegment, t: number): Point {
  const { start, c1, c2, end } = segment;
  const u = 1 - t;
  return [
    u * u * u * start[0] + 3 * u * u * t * c1[0] + 3 * u * t * t * c2[0] + t * t * t * end[0],
    u * u * u * start[1] + 3 * u * u * t * c1[1] + 3 * u * t * t * c2[1] + t * t * t * end[1],
  ];
}

export function sampleSmooth(points: readonly Point[], perSegment = 16): Point[] {
  const last = points.at(-1);
  if (points.length < 3 || !last) return points.slice();
  const steps = Array.from({ length: perSegment }, (_, step) => step / perSegment);
  const samples = cubicSegments(points).flatMap((segment) => steps.map((t) => cubicAt(segment, t)));
  return [...samples, last];
}

export function quadraticPoints(a: Point, b: Point, control: Point | null, steps = 24): Point[] {
  if (!control) return [a, b];
  return Array.from({ length: steps + 1 }, (_, step) => {
    const t = step / steps;
    const u = 1 - t;
    return [
      u * u * a[0] + 2 * u * t * control[0] + t * t * b[0],
      u * u * a[1] + 2 * u * t * control[1] + t * t * b[1],
    ];
  });
}

export function controlFromMidpoint(a: Point, b: Point, mid: Point): Point {
  return [2 * mid[0] - (a[0] + b[0]) / 2, 2 * mid[1] - (a[1] + b[1]) / 2];
}

export function midpointOf(a: Point, b: Point, control: Point | null): Point {
  if (!control) return lerpPoint(a, b, 0.5);
  return [0.25 * a[0] + 0.5 * control[0] + 0.25 * b[0], 0.25 * a[1] + 0.5 * control[1] + 0.25 * b[1]];
}

function segmentsOf(points: readonly Point[]): [Point, Point][] {
  return points.slice(1).map((point, index): [Point, Point] => [points[index] ?? point, point]);
}

export function polylineLength(points: readonly Point[]): number {
  return segmentsOf(points).reduce((total, [a, b]) => total + distance(a, b), 0);
}

export function pointToSegment(point: Point, a: Point, b: Point): number {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const lengthSquared = dx * dx + dy * dy;
  const t =
    lengthSquared === 0 ? 0 : clamp(((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / lengthSquared, 0, 1);
  return distance(point, [a[0] + t * dx, a[1] + t * dy]);
}

export function pointToPolyline(point: Point, points: readonly Point[]): number {
  return segmentsOf(points).reduce((best, [a, b]) => Math.min(best, pointToSegment(point, a, b)), Infinity);
}

export function pointInPolygon(point: Point, polygon: readonly Point[]): boolean {
  const crossings = polygon.filter((current, index) => {
    const previous = polygon[(index + polygon.length - 1) % polygon.length] ?? current;
    const [xi, yi] = current;
    const [xj, yj] = previous;
    return yi > point[1] !== yj > point[1] && point[0] < ((xj - xi) * (point[1] - yi)) / (yj - yi) + xi;
  });
  return crossings.length % 2 === 1;
}

export function arrowHeadPoints(tip: Point, from: Point, size: number): string {
  const angle = Math.atan2(tip[1] - from[1], tip[0] - from[0]);
  const spread = 0.46;
  const left: Point = [tip[0] - size * Math.cos(angle - spread), tip[1] - size * Math.sin(angle - spread)];
  const right: Point = [tip[0] - size * Math.cos(angle + spread), tip[1] - size * Math.sin(angle + spread)];
  return `${left[0]},${left[1]} ${tip[0]},${tip[1]} ${right[0]},${right[1]}`;
}

export function simplify(points: readonly Point[], tolerance: number): Point[] {
  const first = points[0];
  const last = points.at(-1);
  if (points.length < 3 || !first || !last) return points.slice();
  const kept: Point[] = [first];
  for (const point of points.slice(1, -1)) {
    if (distance(kept.at(-1) ?? first, point) >= tolerance) kept.push(point);
  }
  return [...kept, last];
}

export function boundsOf(points: readonly Point[]): Bounds {
  const xs = points.map((point) => point[0]);
  const ys = points.map((point) => point[1]);
  const left = Math.min(...xs);
  const top = Math.min(...ys);
  return { x: left, y: top, w: Math.max(...xs) - left, h: Math.max(...ys) - top };
}
