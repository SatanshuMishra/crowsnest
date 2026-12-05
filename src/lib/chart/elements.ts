import { uid } from "./geometry";
import type {
  ColorKey,
  DashKey,
  HeadKey,
  InkColorKey,
  InkStroke,
  MarkerIcon,
  PlanElement,
  Point,
  RangeKindId,
  RouteElement,
  ShipBuild,
  ShipClass,
  ShipElement,
  ShipState,
  Side,
  TextSize,
} from "./types";

const SAME_SPOT_KM = 1e-6;
const ATTACH_REACH_KM = 0.05;

export type MirrorFlip = "topBottom" | "leftRight";

export function normalHeading(degrees: number): number {
  return ((degrees % 360) + 360) % 360;
}

function mapPoints(element: PlanElement, move: (point: Point) => Point): PlanElement {
  switch (element.kind) {
    case "ship": {
      const [x, y] = move([element.x, element.y]);
      return { ...element, x, y };
    }
    case "text":
    case "marker":
      return { ...element, at: move(element.at) };
    case "arrow":
      return { ...element, a: move(element.a), b: move(element.b), control: element.control ? move(element.control) : null };
    case "route":
    case "area":
      return { ...element, points: element.points.map(move) };
    case "circle":
      return { ...element, c: move(element.c) };
  }
}

export function rotatedAbout(element: PlanElement, centre: Point, degrees: number): PlanElement {
  const angle = (degrees * Math.PI) / 180;
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  const turn = ([x, y]: Point): Point => {
    const dx = x - centre[0];
    const dy = y - centre[1];
    return [centre[0] + dx * cos - dy * sin, centre[1] + dx * sin + dy * cos];
  };
  const moved = mapPoints(element, turn);
  return moved.kind === "ship" ? { ...moved, heading: normalHeading(moved.heading + degrees) } : moved;
}

export function mirrored(element: PlanElement, flip: MirrorFlip, span: number): PlanElement {
  const across = ([x, y]: Point): Point => (flip === "topBottom" ? [x, span - y] : [span - x, y]);
  const moved = mapPoints(element, across);
  if (moved.kind !== "ship") return moved;
  return { ...moved, heading: normalHeading(flip === "topBottom" ? 180 - moved.heading : -moved.heading) };
}

export function translated(element: PlanElement, dx: number, dy: number): PlanElement {
  return mapPoints(element, (point) => [point[0] + dx, point[1] + dy]);
}

export function anchorsOf(element: PlanElement): Point[] {
  switch (element.kind) {
    case "ship":
      return [[element.x, element.y]];
    case "text":
    case "marker":
      return [element.at];
    case "arrow":
      return [element.a, element.b];
    case "route":
    case "area":
      return element.points;
    case "circle":
      return [element.c];
  }
}

export function centreOf(list: readonly PlanElement[]): Point | null {
  const points = list.flatMap(anchorsOf);
  if (!points.length) return null;
  const sum = points.reduce<Point>((total, point) => [total[0] + point[0], total[1] + point[1]], [0, 0]);
  return [sum[0] / points.length, sum[1] / points.length];
}

const sameSpot = (a: Point, b: Point): boolean =>
  Math.abs(a[0] - b[0]) < SAME_SPOT_KM && Math.abs(a[1] - b[1]) < SAME_SPOT_KM;

const isShip = (element: PlanElement): element is ShipElement => element.kind === "ship";

function pinnedRoute(route: RouteElement, spot: Point | undefined): RouteElement {
  const first = route.points[0];
  if (!spot || !first || sameSpot(spot, first)) return route;
  return { ...route, points: [spot, ...route.points.slice(1)] };
}

export function pinRoutes(list: readonly PlanElement[]): PlanElement[] {
  const shipSpots = new Map(list.filter(isShip).map((ship): [string, Point] => [ship.id, [ship.x, ship.y]]));
  return list.map((element) =>
    element.kind === "route" && element.shipId ? pinnedRoute(element, shipSpots.get(element.shipId)) : element,
  );
}

export function attachRoutesAtShips(list: readonly PlanElement[]): PlanElement[] {
  const ships = list.filter(isShip);
  return list.map((element) => {
    const first = element.kind === "route" && !element.shipId ? element.points[0] : undefined;
    if (element.kind !== "route" || !first) return element;
    const ship = ships.find((entry) => Math.hypot(entry.x - first[0], entry.y - first[1]) < ATTACH_REACH_KM);
    return ship ? { ...element, shipId: ship.id } : element;
  });
}

const freshId = (element: PlanElement): string => uid(element.kind === "ship" ? "s" : element.kind.charAt(0));

export function cloneElements(list: readonly PlanElement[], dx = 0, dy = 0): PlanElement[] {
  const fresh = list.map(freshId);
  const firstCopyOf = new Map(
    list.flatMap((element, index) =>
      list.findIndex((other) => other.id === element.id) === index ? [[element.id, fresh[index] ?? freshId(element)] as const] : [],
    ),
  );
  return list.map((element, index) => {
    const copy = { ...translated(element, dx, dy), id: fresh[index] ?? freshId(element) };
    return copy.kind === "route" && copy.shipId ? { ...copy, shipId: firstCopyOf.get(copy.shipId) ?? null } : copy;
  });
}

export type Guard<T> = (value: unknown) => value is T;

export const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

export const isFiniteNumber = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value);

export const isString = (value: unknown): value is string => typeof value === "string";

export const isBoolean = (value: unknown): value is boolean => typeof value === "boolean";

export const isPoint = (value: unknown): value is Point =>
  Array.isArray(value) && value.length === 2 && value.every(isFiniteNumber);

export const arrayOf =
  <T>(guard: Guard<T>): Guard<T[]> =>
  (value: unknown): value is T[] =>
    Array.isArray(value) && value.every(guard);

export const literalOf =
  <T extends string>(members: Record<T, true>): Guard<T> =>
  (value: unknown): value is T =>
    typeof value === "string" && Object.hasOwn(members, value);

const nullable =
  <T>(guard: Guard<T>): Guard<T | null> =>
  (value: unknown): value is T | null =>
    value === null || guard(value);

export const isSide = literalOf<Side>({ ally: true, enemy: true });
export const isShipClass = literalOf<ShipClass>({ dd: true, ca: true, bb: true, cv: true, ss: true });
export const isColorKey = literalOf<ColorKey>({
  ink: true,
  ally: true,
  enemy: true,
  amber: true,
  violet: true,
  blue: true,
  laser: true,
});
export const isInkColorKey = literalOf<InkColorKey>({ laser: true, ink: true, ally: true, enemy: true, violet: true });
export const isDashKey = literalOf<DashKey>({ solid: true, dashed: true, dotted: true });
export const isHeadKey = literalOf<HeadKey>({ none: true, end: true, both: true });
export const isTextSize = literalOf<TextSize>({ sm: true, md: true, lg: true });
export const isMarkerIcon = literalOf<MarkerIcon>({
  smoke: true,
  target: true,
  attention: true,
  flag: true,
  plane: true,
  eye: true,
});
export const isRangeKindId = literalOf<RangeKindId>({
  detect: true,
  air: true,
  main: true,
  torp: true,
  radar: true,
  hydro: true,
  subLoc: true,
  hydrophone: true,
  ping: true,
  airstrike: true,
});
const isShipBuild = literalOf<ShipBuild>({ concealed: true, stock: true });
const isShipState = literalOf<ShipState>({ active: true, unspotted: true });
const isPointList = arrayOf(isPoint);
const isNonEmptyPointList = (value: unknown): value is Point[] => isPointList(value) && value.length > 0;
const isOptionalNumber = (value: unknown): value is number | undefined => value === undefined || isFiniteNumber(value);

export type FieldGuards<T> = { [K in Exclude<keyof T, "kind">]-?: Guard<T[K]> };

export function hasFields(record: Record<string, unknown>, guards: Readonly<Record<string, Guard<unknown>>>): boolean {
  return Object.entries<Guard<unknown>>(guards).every(([key, guard]) => guard(record[key]));
}

type ElementOf<K extends PlanElement["kind"]> = Extract<PlanElement, { kind: K }>;

const ELEMENT_FIELDS: { [K in PlanElement["kind"]]: FieldGuards<ElementOf<K>> } = {
  ship: {
    id: isString,
    side: isSide,
    cls: isShipClass,
    shipId: nullable(isString),
    label: isString,
    heading: isFiniteNumber,
    x: isFiniteNumber,
    y: isFiniteNumber,
    rings: arrayOf(isRangeKindId),
    torpIndex: isOptionalNumber,
    size: isOptionalNumber,
    build: isShipBuild,
    state: isShipState,
  },
  route: {
    id: isString,
    points: isNonEmptyPointList,
    color: isColorKey,
    width: isFiniteNumber,
    dash: isDashKey,
    head: isHeadKey,
    shipId: nullable(isString),
    knots: isOptionalNumber,
  },
  arrow: {
    id: isString,
    a: isPoint,
    b: isPoint,
    control: nullable(isPoint),
    color: isColorKey,
    width: isFiniteNumber,
    dash: isDashKey,
    head: isHeadKey,
  },
  circle: {
    id: isString,
    c: isPoint,
    r: isFiniteNumber,
    color: isColorKey,
    width: isFiniteNumber,
    dash: isDashKey,
    showRadius: isBoolean,
  },
  area: { id: isString, points: isNonEmptyPointList, color: isColorKey, dash: isDashKey },
  text: { id: isString, at: isPoint, text: isString, color: isColorKey, size: isTextSize },
  marker: { id: isString, at: isPoint, icon: isMarkerIcon, color: isColorKey },
};

const isElementKind = (value: unknown): value is PlanElement["kind"] =>
  typeof value === "string" && Object.hasOwn(ELEMENT_FIELDS, value);

export function isPlanElement(value: unknown): value is PlanElement {
  return isRecord(value) && isElementKind(value.kind) && hasFields(value, ELEMENT_FIELDS[value.kind]);
}

const INK_FIELDS: FieldGuards<InkStroke> = {
  id: isString,
  points: isPointList,
  color: isInkColorKey,
  width: isFiniteNumber,
};

export function isInkStroke(value: unknown): value is InkStroke {
  return isRecord(value) && hasFields(value, INK_FIELDS);
}

function knownFields(value: object, guards: object): Record<string, unknown> {
  const source = new Map(Object.entries(value));
  return Object.fromEntries(
    Object.keys(guards)
      .filter((key) => source.get(key) !== undefined)
      .map((key) => [key, source.get(key)]),
  );
}

export function knownElement(element: PlanElement): PlanElement {
  const known = { ...knownFields(element, ELEMENT_FIELDS[element.kind]), kind: element.kind } as PlanElement;
  return known.kind === "ship" ? { ...known, rings: [...new Set(known.rings)] } : known;
}

export function knownInkStroke(stroke: InkStroke): InkStroke {
  return knownFields(stroke, INK_FIELDS) as unknown as InkStroke;
}
