import type { BoardView } from "./board.svelte";
import { RANGE_BY_ID, rangeValue, shipById, speedOf, type CatalogIndex } from "./catalog.svelte";
import { anchorsOf } from "./elements";
import {
  arrowHeadPoints,
  bearing,
  clamp,
  DEFAULT_KNOTS,
  distance,
  formatDuration,
  formatKm,
  GRID_ROWS,
  lerpPoint,
  midpointOf,
  playableOrigin,
  pointInPolygon,
  pointToPolyline,
  polylineLength,
  quadraticPoints,
  sampleSmooth,
  smoothPath,
  travelSeconds,
} from "./geometry";
import type {
  ArrowElement,
  ChartMap,
  ColorKey,
  DashKey,
  HeadKey,
  InkColorKey,
  InkStroke,
  MarkerElement,
  PlanElement,
  Point,
  RangeKindId,
  RouteElement,
  ShipElement,
  Side,
  TextElement,
  TextSize,
} from "./types";

export type PlanTone = ColorKey | InkColorKey | Side;

export const DASHES: Readonly<Record<DashKey, string>> = { solid: "", dashed: "9 7", dotted: "0.5 7" };
export const FONT_PX: Readonly<Record<TextSize, number>> = { sm: 12, md: 14, lg: 18 };
export const SHIP_SIZE_MIN = 1;
export const SHIP_SIZE_MAX = 10;
export const DEFAULT_SHIP_SIZE = 5;
export const DEFAULT_HEADING = 90;
const SHIP_PX_PER_SIZE = 4;
const ONION_SCALE = 0.85;
const HIT_PER_PX = 0.65;
const RING_PER_PX = 0.725;
export const HALO_SPREAD = 3.2;
export const ROTATE_REACH_PX = 34;
export const GROUP_TURN_REACH_PX = 30;
export const SNAP_REACH_PX = 14;
export const ERASER_PX = 9;
export const MARKER_PX = 13;
export const LASER_HOLD_MS = 1200;
export const LASER_FADE_MS = 500;
export const RING_LABEL_ANGLES: readonly number[] = [-90, -62, -118, -34, -146, 90, 62, 118];

export const clampShipSize = (size: number): number => Math.round(clamp(size, SHIP_SIZE_MIN, SHIP_SIZE_MAX));
export const isShipSize = (value: unknown): value is number =>
  typeof value === "number" && Number.isInteger(value) && value >= SHIP_SIZE_MIN && value <= SHIP_SIZE_MAX;
export const shipSizeOf = (ship: { size?: number }): number => clampShipSize(ship.size ?? DEFAULT_SHIP_SIZE);
export const shipPx = (size: number): number => SHIP_PX_PER_SIZE * (clampShipSize(size) + 1);
export const onionShipPx = (size: number): number => shipPx(size) * ONION_SCALE;
export const shipHitRadius = (size: number): number => shipPx(size) * HIT_PER_PX;
export const shipRingRadius = (size: number): number => shipPx(size) * RING_PER_PX;

export const colorVar = (key: PlanTone): string => (key === "laser" ? "var(--laser)" : `var(--plan-${key})`);

export const dashOf = (dash: DashKey): string | undefined => DASHES[dash] || undefined;

export const textWidth = (text: string, size: number): number => Math.max(text.length * size * 0.56, 12);

export const pad3 = (degrees: number): string => String(degrees).padStart(3, "0");

export function polylinePath(points: readonly Point[], closed = false): string {
  if (points.length < 2) return "";
  const moves = points.map((point, index) => `${index ? "L" : "M"}${point[0]} ${point[1]}`).join("");
  return closed ? `${moves}Z` : moves;
}

export const pointsAttr = (points: readonly Point[]): string =>
  points.map((point) => `${point[0]},${point[1]}`).join(" ");

export function arrowPath(element: Pick<ArrowElement, "a" | "b" | "control">): string {
  const { a, b, control } = element;
  return control
    ? `M${a[0]} ${a[1]}Q${control[0]} ${control[1]} ${b[0]} ${b[1]}`
    : `M${a[0]} ${a[1]}L${b[0]} ${b[1]}`;
}

export function inkPath(points: readonly Point[]): string {
  const [first] = points;
  if (!first) return "";
  return smoothPath(points.length > 1 ? points : [first, first]);
}

function backOff(samples: readonly Point[], reach: number): Point | null {
  const tip = samples.at(-1);
  if (!tip || samples.length < 2) return null;
  const earlier = samples.slice(0, -1).reverse();
  return earlier.find((point) => distance(point, tip) >= reach) ?? earlier.at(-1) ?? null;
}

export function arrowHeads(samples: readonly Point[], head: HeadKey, width: number, k: number): string[] {
  const ends: readonly (readonly Point[])[] =
    head === "none" ? [] : head === "end" ? [samples] : [samples, [...samples].reverse()];
  const size = (7 + width * 1.6) / k;
  return ends.flatMap((list) => {
    const tip = list.at(-1);
    const from = backOff(list, 10 / k);
    return tip && from ? [arrowHeadPoints(tip, from, size)] : [];
  });
}

export const arrowSamples = (element: Pick<ArrowElement, "a" | "b" | "control">): Point[] =>
  quadraticPoints(element.a, element.b, element.control);

export function shipCaption(ship: Pick<ShipElement, "label" | "shipId">, index: CatalogIndex): string {
  return ship.label || shipById(index, ship.shipId)?.name || "";
}

export interface RouteStats {
  km: number;
  knots: number;
  seconds: number;
  ship: ShipElement | null;
}

export function routeStats(route: RouteElement, ships: readonly ShipElement[], index: CatalogIndex): RouteStats {
  const km = polylineLength(sampleSmooth(route.points));
  const ship = route.shipId ? (ships.find((entry) => entry.id === route.shipId) ?? null) : null;
  const knots = route.knots ?? (ship ? speedOf(index, ship) : DEFAULT_KNOTS);
  return { km, knots, seconds: travelSeconds(km, knots), ship };
}

export const routeCaption = (stats: RouteStats): string => `${formatKm(stats.km)} · ${formatDuration(stats.seconds)}`;

export interface ShipPose {
  x: number;
  y: number;
  heading: number;
}

export type LabelAnchor = "middle" | "start" | "end";

export interface LabelSpot {
  x: number;
  y: number;
  anchor: LabelAnchor;
}

export const labelSpotBelow = (half: number): LabelSpot => ({ x: 0, y: half + 11, anchor: "middle" });

type Box = readonly [number, number, number, number];

interface LabelOption {
  spot: LabelSpot;
  box: Box;
}

const overlaps = (a: Box, b: Box): boolean =>
  a[0] < b[0] + b[2] && a[0] + a[2] > b[0] && a[1] < b[1] + b[3] && a[1] + a[3] > b[1];

function obstacleBox(element: TextElement | MarkerElement, k: number): Box {
  const [x, y] = element.at;
  if (element.kind === "marker") return [x * k - MARKER_PX, y * k - MARKER_PX, MARKER_PX * 2, MARKER_PX * 2];
  const size = FONT_PX[element.size];
  return [x * k - 4, y * k - size * 0.75, textWidth(element.text, size) + 8, size * 1.5];
}

function labelOptions(sx: number, sy: number, width: number, half: number): LabelOption[] {
  return [
    { spot: labelSpotBelow(half), box: [sx - width / 2, sy + half + 1, width, 14] },
    { spot: { x: 0, y: -(half + 6), anchor: "middle" }, box: [sx - width / 2, sy - half - 16, width, 14] },
    { spot: { x: half + 3, y: 4, anchor: "start" }, box: [sx + half + 2, sy - 7, width, 14] },
    { spot: { x: -(half + 3), y: 4, anchor: "end" }, box: [sx - half - 2 - width, sy - 7, width, 14] },
  ];
}

export interface LabelPlacement {
  ships: readonly ShipElement[];
  k: number;
  captionOf: (ship: ShipElement) => string;
  poses?: ReadonlyMap<string, ShipPose> | null;
  selected?: ReadonlySet<string>;
  obstacles?: readonly (TextElement | MarkerElement)[];
}

export function placeShipLabels(placement: LabelPlacement): Map<string, LabelSpot | null> {
  const { ships, k, captionOf, poses = null, selected = new Set<string>(), obstacles = [] } = placement;
  const at = (ship: ShipElement): Point => {
    const pose = poses?.get(ship.id);
    return pose ? [pose.x, pose.y] : [ship.x, ship.y];
  };
  const halfOf = (ship: ShipElement): number => shipPx(shipSizeOf(ship)) / 2;
  const marks = ships.map((ship): Box => {
    const [x, y] = at(ship);
    const half = halfOf(ship);
    return [x * k - half, y * k - half, half * 2, half * 2];
  });
  const order = [...ships].sort(
    (a, b) => Number(selected.has(b.id)) - Number(selected.has(a.id)) || (a.side === "ally" ? -1 : 1),
  );
  const start = { taken: [...marks, ...obstacles.map((element) => obstacleBox(element, k))], placed: new Map<string, LabelSpot | null>() };
  return order.reduce((state, ship) => {
    const caption = captionOf(ship);
    if (!caption) return state;
    const [x, y] = at(ship);
    const options = labelOptions(x * k, y * k, caption.length * 6.4 + 6, halfOf(ship));
    const free = options.find((option) => !state.taken.some((box) => overlaps(option.box, box)));
    const fallback = selected.has(ship.id) ? (options[0]?.spot ?? null) : null;
    return {
      taken: free ? [...state.taken, free.box] : state.taken,
      placed: new Map(state.placed).set(ship.id, free ? free.spot : fallback),
    };
  }, start).placed;
}

export interface RingSpec {
  id: RangeKindId;
  r: number;
  dash: string | undefined;
  fill: number;
  width: number;
  label: string;
  labelAt: Point;
}

export function shipRings(ship: ShipElement, index: CatalogIndex): RingSpec[] {
  return ship.rings.flatMap((id, position): RingSpec[] => {
    const kind = RANGE_BY_ID.get(id);
    const r = rangeValue(index, ship, id);
    if (!kind || !r) return [];
    const angle = ((RING_LABEL_ANGLES[position % RING_LABEL_ANGLES.length] ?? -90) * Math.PI) / 180;
    return [
      {
        id,
        r,
        dash: kind.dash || undefined,
        fill: kind.fill,
        width: kind.width ? 1.1 : 1.4,
        label: `${kind.label} ${formatKm(r)}`,
        labelAt: [ship.x + Math.cos(angle) * r, ship.y + Math.sin(angle) * r],
      },
    ];
  });
}

export interface Ruler {
  a: Point;
  b: Point;
  knots: number | null;
}

export interface RulerReadout {
  distance: string;
  detail: string;
  mid: Point;
}

export function rulerReadout(ruler: Ruler): RulerReadout {
  const km = distance(ruler.a, ruler.b);
  const degrees = Math.round(bearing(ruler.a, ruler.b)) % 360;
  const knots = ruler.knots ?? DEFAULT_KNOTS;
  return {
    distance: formatKm(km),
    detail: `${pad3(degrees)}° · ${formatDuration(travelSeconds(km, knots))} at ${knots} kn`,
    mid: lerpPoint(ruler.a, ruler.b, 0.5),
  };
}

export interface OnionGhost {
  ship: ShipElement;
  to: Point | null;
}

const ONION_STILL_KM = 0.05;

export function onionGhosts(
  previous: readonly PlanElement[],
  current: readonly PlanElement[],
  showEnemies: boolean,
): OnionGhost[] {
  const now = new Map(current.filter(isShip).map((ship) => [ship.id, ship]));
  return previous.filter(isShip).flatMap((ship): OnionGhost[] => {
    if (!showEnemies && ship.side === "enemy") return [];
    const later = now.get(ship.id);
    if (!later) return [{ ship, to: null }];
    const moved = Math.hypot(later.x - ship.x, later.y - ship.y) > ONION_STILL_KM;
    return moved ? [{ ship, to: [later.x, later.y] }] : [];
  });
}

export const isShip = (element: PlanElement): element is ShipElement => element.kind === "ship";

export type ElementOfKind<K extends PlanElement["kind"]> = Extract<PlanElement, { kind: K }>;

export function ofKind<K extends PlanElement["kind"]>(list: readonly PlanElement[], kind: K): ElementOfKind<K>[] {
  return list.filter((element): element is ElementOfKind<K> => element.kind === kind);
}

export type HandleType = "a" | "b" | "bend" | "point" | "insert" | "radius" | "rotate" | "turn";

export interface HandleRef {
  id: string;
  type: HandleType;
  index: number;
}

export interface HandleSpot extends HandleRef {
  at: Point;
}

const HANDLE_TYPES: ReadonlySet<string> = new Set<HandleType>(["a", "b", "bend", "point", "insert", "radius", "rotate", "turn"]);

const isHandleType = (value: string): value is HandleType => HANDLE_TYPES.has(value);

export const handleKey = (ref: HandleRef): string => `${ref.id}:${ref.type}:${ref.index}`;

export function parseHandle(value: string): HandleRef | null {
  const [id, type, index] = value.split(":");
  const at = Number(index);
  if (!id || !type || !isHandleType(type) || !Number.isInteger(at)) return null;
  return { id, type, index: at };
}

function pathHandles(id: string, points: readonly Point[], closed: boolean): HandleSpot[] {
  const gaps = closed ? points.length : points.length - 1;
  const inserts = points.slice(0, Math.max(0, gaps)).map((point, index): HandleSpot => {
    const next = points[(index + 1) % points.length] ?? point;
    return { id, type: "insert", index: index + 1, at: lerpPoint(point, next, 0.5) };
  });
  const corners = points.map((point, index): HandleSpot => ({ id, type: "point", index, at: point }));
  return [...inserts, ...corners];
}

export function handlesOf(element: PlanElement): HandleSpot[] {
  const id = element.id;
  switch (element.kind) {
    case "arrow":
      return [
        { id, type: "a", index: 0, at: element.a },
        { id, type: "b", index: 0, at: element.b },
        { id, type: "bend", index: 0, at: midpointOf(element.a, element.b, element.control) },
      ];
    case "route":
      return pathHandles(id, element.points, false);
    case "area":
      return pathHandles(id, element.points, true);
    case "circle":
      return [{ id, type: "radius", index: 0, at: [element.c[0] + element.r, element.c[1]] }];
    case "ship":
    case "text":
    case "marker":
      return [];
  }
}

export function rotateHandleOffset(heading: number, reach = ROTATE_REACH_PX): Point {
  const angle = ((heading - 90) * Math.PI) / 180;
  return [Math.cos(angle) * reach, Math.sin(angle) * reach];
}

export function gridPath(map: Pick<ChartMap, "imageKm" | "km">): string {
  const origin = playableOrigin(map);
  const cell = map.km / 10;
  const end = origin + map.km;
  return Array.from({ length: 9 }, (_, step) => {
    const at = origin + cell * (step + 1);
    return `M${at} ${origin}V${end}M${origin} ${at}H${end}`;
  }).join("");
}

export interface GridLabel {
  text: string;
  at: Point;
}

export function gridLabels(map: Pick<ChartMap, "imageKm" | "km">): { columns: GridLabel[]; rows: GridLabel[] } {
  const origin = playableOrigin(map);
  const cell = map.km / 10;
  const centres = Array.from({ length: 10 }, (_, index) => origin + cell * (index + 0.5));
  return {
    columns: centres.map((centre, index) => ({ text: String(index + 1), at: [centre, origin] })),
    rows: centres.map((centre, index) => ({ text: GRID_ROWS.charAt(index), at: [origin, centre] })),
  };
}

export function outsidePath(map: Pick<ChartMap, "imageKm" | "km">): string | null {
  const origin = playableOrigin(map);
  if (origin <= 0) return null;
  const outer = map.imageKm;
  const far = origin + map.km;
  return `M0 0H${outer}V${outer}H0ZM${origin} ${origin}V${far}H${far}V${origin}Z`;
}

export function capCaption(base: boolean, letter: string, side: Side | "neutral"): string {
  if (!base) return letter;
  return side === "ally" ? "Our base" : "Enemy base";
}

export const capTone = (side: Side | "neutral"): string => (side === "neutral" ? "var(--plan-cap)" : colorVar(side));

function textBox(element: TextElement, k: number): [Point, Point] {
  const size = FONT_PX[element.size];
  const [x, y] = element.at;
  return [
    [x - 4 / k, y - (size * 0.75) / k],
    [x + (textWidth(element.text, size) + 4) / k, y + (size * 0.75) / k],
  ];
}

export function elementTouches(element: PlanElement, point: Point, reach: number, k: number): boolean {
  switch (element.kind) {
    case "ship":
      return false;
    case "route":
      return pointToPolyline(point, sampleSmooth(element.points)) <= reach + element.width / 2 / k;
    case "arrow":
      return pointToPolyline(point, arrowSamples(element)) <= reach + element.width / 2 / k;
    case "circle":
      return distance(point, element.c) <= element.r + reach;
    case "area":
      return pointInPolygon(point, element.points) || pointToPolyline(point, [...element.points, ...element.points.slice(0, 1)]) <= reach;
    case "marker":
      return distance(point, element.at) <= reach + MARKER_PX / k;
    case "text": {
      const [low, high] = textBox(element, k);
      const nearest: Point = [clamp(point[0], low[0], high[0]), clamp(point[1], low[1], high[1])];
      return distance(point, nearest) <= reach;
    }
  }
}

export function strokeTouches(stroke: InkStroke, point: Point, reach: number, k: number): boolean {
  const [first] = stroke.points;
  if (!first) return false;
  const line = stroke.points.length > 1 ? stroke.points : [first, first];
  return pointToPolyline(point, line) <= reach + stroke.width / 2 / k;
}

export function insideBox(corner: Point, other: Point, point: Point): boolean {
  return (
    point[0] >= Math.min(corner[0], other[0]) &&
    point[0] <= Math.max(corner[0], other[0]) &&
    point[1] >= Math.min(corner[1], other[1]) &&
    point[1] <= Math.max(corner[1], other[1])
  );
}

export function marqueeHits(elements: readonly PlanElement[], corner: Point, other: Point, showEnemies: boolean): string[] {
  return elements
    .filter((element) => showEnemies || element.kind !== "ship" || element.side !== "enemy")
    .filter((element) => anchorsOf(element).every((point) => insideBox(corner, other, point)))
    .map((element) => element.id);
}

export const laserFade = (idleMs: number): number =>
  idleMs < LASER_HOLD_MS ? 1 : Math.max(0, 1 - (idleMs - LASER_HOLD_MS) / LASER_FADE_MS);

export const easeInOut = (t: number): number => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);

export const easeOut = (t: number): number => 1 - Math.pow(1 - t, 3);

export function tweenedPoses(
  elements: readonly PlanElement[],
  from: ReadonlyMap<string, ShipPose>,
  eased: number,
): Map<string, ShipPose> {
  return new Map(
    elements.filter(isShip).flatMap((ship): [string, ShipPose][] => {
      const start = from.get(ship.id);
      if (!start) return [];
      const turn = ((ship.heading - start.heading + 540) % 360) - 180;
      return [
        [
          ship.id,
          {
            x: start.x + (ship.x - start.x) * eased,
            y: start.y + (ship.y - start.y) * eased,
            heading: start.heading + turn * eased,
          },
        ],
      ];
    }),
  );
}

export interface Insets {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

export const BOARD_INSETS: Insets = { left: 58, right: 14, top: 14, bottom: 44 };
export const ZOOM_OUT_LIMIT = 0.5;
export const ZOOM_IN_LIMIT = 16;

export function fitScale(map: Pick<ChartMap, "km">, width: number, height: number, insets: Insets = BOARD_INSETS): number {
  const span = map.km;
  if (span <= 0) return 1;
  return Math.max(1, Math.min((width - insets.left - insets.right) / span, (height - insets.top - insets.bottom) / span));
}

export function fittedView(
  map: Pick<ChartMap, "km" | "imageKm">,
  width: number,
  height: number,
  insets: Insets = BOARD_INSETS,
): BoardView {
  const k = fitScale(map, width, height, insets);
  const centre = map.imageKm / 2;
  return {
    k,
    x: insets.left + (width - insets.left - insets.right) / 2 - centre * k,
    y: insets.top + (height - insets.top - insets.bottom) / 2 - centre * k,
  };
}

export function zoomedView(view: BoardView, factor: number, sx: number, sy: number, fitK: number): BoardView {
  const k = clamp(view.k * factor, fitK * ZOOM_OUT_LIMIT, fitK * ZOOM_IN_LIMIT);
  const ratio = k / view.k;
  return { k, x: sx - (sx - view.x) * ratio, y: sy - (sy - view.y) * ratio };
}

export const blendView = (from: BoardView, to: BoardView, eased: number): BoardView => ({
  x: from.x + (to.x - from.x) * eased,
  y: from.y + (to.y - from.y) * eased,
  k: from.k + (to.k - from.k) * eased,
});


export const clampToSquare = (point: Point, size: number): Point => [clamp(point[0], 0, size), clamp(point[1], 0, size)];
