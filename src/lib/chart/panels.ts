import { normalHeading, type Drawing } from "./actions";
import { foldName, nationName, roman } from "./catalog.svelte";
import {
  clamp,
  DEFAULT_KNOTS,
  formatDuration,
  formatKm,
  gridSquare,
  playableOrigin,
  polylineLength,
  quadraticPoints,
  sampleSmooth,
  travelSeconds,
} from "./geometry";
import { CLASSES } from "./hulls";
import {
  planOrder,
  topLevelPlans,
  type ChartPanels,
  type DrawTool,
  type LayerName,
  type SaveState,
} from "./store.svelte";
import type {
  ChartMap,
  ChartShip,
  ColorKey,
  DashKey,
  HeadKey,
  InkColorKey,
  Library,
  MarkerIcon,
  Page,
  Plan,
  PlanElement,
  PlanGroup,
  Point,
  RouteElement,
  ShipClass,
  ShipElement,
  Side,
  TextSize,
} from "./types";
import type { ChartIconName } from "./ui-types";

export interface Choice<T> {
  value: T;
  label: string;
}

export const COLOR_NAMES: Readonly<Record<ColorKey, string>> = {
  ink: "Ink",
  ally: "Friendly",
  enemy: "Enemy",
  amber: "Amber",
  violet: "Violet",
  blue: "Blue",
  laser: "Signal",
};

export const DRAW_COLORS: readonly ColorKey[] = ["ink", "ally", "enemy", "amber", "violet", "blue"];
export const ELEMENT_COLORS: readonly ColorKey[] = [...DRAW_COLORS, "laser"];
export const INK_COLORS: readonly InkColorKey[] = ["laser", "ink", "ally", "enemy", "violet"];

export const colorVar = (key: ColorKey): string => (key === "laser" ? "var(--laser)" : `var(--plan-${key})`);

export const MARKERS: readonly Choice<MarkerIcon>[] = [
  { value: "smoke", label: "Smoke" },
  { value: "target", label: "Focus" },
  { value: "attention", label: "Danger" },
  { value: "flag", label: "Rally" },
  { value: "plane", label: "Aircraft" },
  { value: "eye", label: "Spotting" },
];

export interface DrawToolInfo {
  id: DrawTool;
  icon: ChartIconName;
  label: string;
  key: string;
}

export const DRAW_TOOL_INFO: Readonly<Record<DrawTool, DrawToolInfo>> = {
  arrow: { id: "arrow", icon: "arrow", label: "Arrow", key: "A" },
  curve: { id: "curve", icon: "route", label: "Curved arrow", key: "C" },
  route: { id: "route", icon: "speed", label: "Route", key: "R" },
  line: { id: "line", icon: "line", label: "Line", key: "L" },
  circle: { id: "circle", icon: "circle", label: "Circle", key: "O" },
  area: { id: "area", icon: "area", label: "Area", key: "Z" },
  text: { id: "text", icon: "text", label: "Text", key: "T" },
  marker: { id: "marker", icon: "marker", label: "Marker", key: "P" },
};

export const DRAW_TOOLS: readonly DrawToolInfo[] = Object.values(DRAW_TOOL_INFO);

export const LINE_TOOLS: ReadonlySet<DrawTool> = new Set<DrawTool>(["arrow", "curve", "route", "line"]);

export const LINE_WIDTHS: readonly Choice<number>[] = [
  { value: 1.5, label: "Thin" },
  { value: 2.5, label: "Regular" },
  { value: 4, label: "Bold" },
];

export const PEN_WIDTHS: readonly Choice<number>[] = [
  { value: 2, label: "Fine" },
  { value: 3, label: "Regular" },
  { value: 5, label: "Marker" },
];

export interface DashChoice extends Choice<DashKey> {
  pattern: string;
}

export const DASHES: readonly DashChoice[] = [
  { value: "solid", label: "Solid", pattern: "" },
  { value: "dashed", label: "Dashed", pattern: "5 4" },
  { value: "dotted", label: "Dotted", pattern: "0.1 4" },
];

export interface HeadChoice extends Choice<HeadKey> {
  icon: ChartIconName;
  short: string;
}

export const HEADS: readonly HeadChoice[] = [
  { value: "end", label: "Arrow at the end", icon: "arrow", short: "End" },
  { value: "both", label: "Arrows at both ends", icon: "swap", short: "Both" },
  { value: "none", label: "No arrow", icon: "line", short: "None" },
];

export interface SizeChoice extends Choice<TextSize> {
  short: string;
}

export const TEXT_SIZES: readonly SizeChoice[] = [
  { value: "sm", label: "Small", short: "S" },
  { value: "md", label: "Medium", short: "M" },
  { value: "lg", label: "Large", short: "L" },
];

export interface LayerOption {
  id: LayerName;
  label: string;
  hint?: string;
}

export const LAYER_OPTIONS: readonly LayerOption[] = [
  { id: "grid", label: "Grid", hint: "G" },
  { id: "caps", label: "Caps and bases" },
  { id: "ranges", label: "Range rings" },
  { id: "labels", label: "Names and measurements" },
  { id: "enemies", label: "Enemy ships" },
  { id: "ink", label: "Ink", hint: "I" },
  { id: "onion", label: "Previous page as a ghost" },
];

export const SIDE_NAMES: Readonly<Record<Side, string>> = { ally: "Friendly", enemy: "Enemy" };

export const className = (cls: ShipClass): string => CLASSES.find((entry) => entry.id === cls)?.name ?? cls;

export const withKey = (label: string, key?: string): string => (key ? `${label}  ${key}` : label);

export const countOf = (count: number, one: string, many = `${one}s`): string =>
  `${count} ${count === 1 ? one : many}`;

const SCALE_STEPS_KM = [0.5, 1, 2, 3, 5, 10, 15, 20];
const SCALE_TARGET_PX = 110;
const SCALE_SLACK = 0.7;

export interface ScaleBar {
  km: number;
  px: number;
}

export function niceScale(k: number): ScaleBar {
  const target = (SCALE_TARGET_PX / k) * SCALE_SLACK;
  const km = SCALE_STEPS_KM.find((step) => step >= target) ?? SCALE_STEPS_KM.at(-1) ?? 1;
  return { km, px: km * k };
}

export const zoomPercent = (k: number, fitK: number): number => Math.round((k / fitK) * 100);

export type LayoutTier = "compact" | "narrow" | "wide";

export const NARROW_MIN_WIDTH = 1024;
export const WIDE_MIN_WIDTH = 1180;

export function layoutTier(width: number): LayoutTier {
  if (width < NARROW_MIN_WIDTH) return "compact";
  return width < WIDE_MIN_WIDTH ? "narrow" : "wide";
}

const TIER_RANK: Readonly<Record<LayoutTier, number>> = { compact: 0, narrow: 1, wide: 2 };

const TIER_PANELS: Readonly<Record<LayoutTier, ChartPanels>> = {
  compact: { library: false, inspector: false },
  narrow: { library: false, inspector: true },
  wide: { library: true, inspector: true },
};

export function panelsForTier(panels: ChartPanels, from: LayoutTier, to: LayoutTier): ChartPanels {
  if (from === to) return panels;
  const fitting = TIER_PANELS[to];
  return TIER_RANK[to] > TIER_RANK[from]
    ? { library: panels.library || fitting.library, inspector: panels.inspector || fitting.inspector }
    : { library: panels.library && fitting.library, inspector: panels.inspector && fitting.inspector };
}

export const isClock = (value: string): boolean => /^[0-9]{1,2}:[0-5][0-9]$/.test(value.trim());

function numberFrom(raw: string): number | null {
  const value = Number(raw);
  return raw.trim() === "" || !Number.isFinite(value) ? null : value;
}

export function headingFrom(raw: string, fallback: number): number {
  const value = numberFrom(raw);
  return value === null ? fallback : normalHeading(Math.round(value));
}

export const MIN_RADIUS_KM = 0.1;

export function radiusFrom(raw: string, fallback: number): number {
  const value = numberFrom(raw);
  return value === null ? fallback : Math.max(MIN_RADIUS_KM, value);
}

export interface RouteStats {
  km: number;
  knots: number;
  seconds: number;
  ship: ShipElement | null;
}

export type SpeedOf = (ship: ShipElement) => number;

export function routeStats(route: RouteElement, ships: readonly ShipElement[], speedOf: SpeedOf): RouteStats {
  const km = polylineLength(sampleSmooth(route.points));
  const ship = route.shipId ? (ships.find((entry) => entry.id === route.shipId) ?? null) : null;
  const knots = route.knots ?? (ship ? speedOf(ship) : DEFAULT_KNOTS);
  return { km, knots, seconds: travelSeconds(km, knots), ship };
}

export function polygonArea(points: readonly Point[]): number {
  const doubled = points.reduce((sum, [x1, y1], index) => {
    const [x2, y2] = points[(index + 1) % points.length] ?? [x1, y1];
    return sum + x1 * y2 - x2 * y1;
  }, 0);
  return Math.abs(doubled) / 2;
}

export interface Heading {
  title: string;
  meta: string;
}

export interface DrawingHeading extends Heading {
  icon: ChartIconName;
}

export function shipHeading(element: ShipElement, ship: ChartShip | null): Heading {
  const side = SIDE_NAMES[element.side];
  if (!ship) {
    return {
      title: `${side} ${className(element.cls).toLowerCase()}`,
      meta: "No ship chosen, so ranges use typical values for the class",
    };
  }
  return {
    title: ship.name,
    meta: `Tier ${roman(ship.tier)} · ${nationName(ship.nation)} · ${className(ship.cls)} · ${side}`,
  };
}

export const shipCaption = (element: ShipElement, ship: ChartShip | null): string => element.label || ship?.name || "";

export function drawingHeading(element: Drawing, ships: readonly ShipElement[], speedOf: SpeedOf): DrawingHeading {
  switch (element.kind) {
    case "arrow": {
      const meta = formatKm(polylineLength(quadraticPoints(element.a, element.b, element.control)));
      if (element.head === "none") return { title: "Line", meta, icon: "line" };
      return { title: element.control ? "Curved arrow" : "Arrow", meta, icon: "arrow" };
    }
    case "route": {
      const stats = routeStats(element, ships, speedOf);
      return {
        title: "Route",
        meta: `${formatKm(stats.km)} · ${formatDuration(stats.seconds)} at ${stats.knots} kn`,
        icon: "speed",
      };
    }
    case "circle":
      return { title: "Circle", meta: `Radius ${formatKm(element.r)}`, icon: "circle" };
    case "area":
      return { title: "Area", meta: `${polygonArea(element.points).toFixed(1)} km²`, icon: "area" };
    case "text":
      return { title: "Note", meta: "", icon: "text" };
    case "marker":
      return { title: "Marker", meta: "", icon: element.icon };
  }
}

export function selectionSummary(list: readonly PlanElement[]): string {
  const ships = list.filter((element) => element.kind === "ship").length;
  const drawings = list.length - ships;
  return [ships ? countOf(ships, "ship") : "", drawings ? countOf(drawings, "drawing") : ""]
    .filter((part) => part !== "")
    .join(", ");
}

export function pageSummary(page: Page, index: number, count: number): string {
  const drawn = page.elements.filter((element) => element.kind !== "ship").length;
  const ink = page.ink.length;
  return `Page ${index + 1} of ${count} · ${countOf(drawn, "drawing")} · ${ink} ink ${ink === 1 ? "stroke" : "strokes"}`;
}

export function fleetMeta(ship: ShipElement): string {
  if (ship.state === "unspotted") return "Unspotted";
  return ship.rings.length ? countOf(ship.rings.length, "ring") : "";
}

export const planMeta = (mapName: string, modeLabel: string, pages: number): string =>
  `${mapName} · ${modeLabel} · ${countOf(pages, "page")}`;

export interface GroupView {
  group: PlanGroup;
  plans: Plan[];
  open: boolean;
}

export type MapNameOf = (mapId: string) => string;

export function planMatches(plan: Plan, mapName: string, query: string): boolean {
  const needle = foldName(query.trim());
  return !needle || foldName(plan.name).includes(needle) || foldName(mapName).includes(needle);
}

export function libraryView(library: Library, query: string, mapNameOf: MapNameOf): GroupView[] {
  const searching = query.trim() !== "";
  return library.groups.flatMap((group) => {
    const plans = group.planIds.flatMap((id) => {
      const plan = library.plans[id];
      return plan && planMatches(plan, mapNameOf(plan.mapId), query) ? [plan] : [];
    });
    if (searching && !plans.length) return [];
    return [{ group, plans, open: searching || !group.collapsed }];
  });
}

export function topLevelView(library: Library, query: string, mapNameOf: MapNameOf): Plan[] {
  return topLevelPlans(library).filter((plan) => planMatches(plan, mapNameOf(plan.mapId), query));
}

export interface DropSpot {
  groupId: string | null;
  beforeId: string | null;
}

export function planDrop(library: Library, planId: string, spot: DropSpot): DropSpot | null {
  if (spot.groupId !== null) return spot.beforeId === planId ? null : spot;
  const grouped = library.groups.some((group) => group.planIds.includes(planId));
  return grouped ? { groupId: null, beforeId: null } : null;
}

export function plansOnMap(library: Library, mapId: string): Plan[] {
  return planOrder(library).flatMap((id) => {
    const plan = library.plans[id];
    return plan?.mapId === mapId ? [plan] : [];
  });
}

export function shiftedBefore(planIds: readonly string[], planId: string, delta: -1 | 1): string | null | undefined {
  const at = planIds.indexOf(planId);
  const rest = planIds.filter((id) => id !== planId);
  const next = at + delta;
  if (at < 0 || next < 0 || next > rest.length) return undefined;
  return rest[next] ?? null;
}

export function toggledPick(picked: readonly string[], planId: string, seed: string | null): string[] {
  const base = picked.length || seed === null ? [...picked] : [seed];
  return base.includes(planId) ? base.filter((id) => id !== planId) : [...base, planId];
}

export function pickedRange(order: readonly string[], from: string | null, to: string): string[] {
  const start = from === null ? -1 : order.indexOf(from);
  const end = order.indexOf(to);
  if (end < 0) return [];
  if (start < 0) return [to];
  return order.slice(Math.min(start, end), Math.max(start, end) + 1);
}

export function inListOrder(order: readonly string[], picked: readonly string[]): string[] {
  const listed = order.filter((id) => picked.includes(id));
  return [...listed, ...picked.filter((id) => !order.includes(id))];
}

export interface Rect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface Size {
  width: number;
  height: number;
}

export type MenuPlacement = "below" | "above";

export const MENU_MARGIN = 8;
export const MENU_GAP = 6;

export const pointRect = (x: number, y: number): Rect => ({ left: x, top: y, right: x, bottom: y });

export function placeMenu(anchor: Rect, size: Size, viewport: Size, placement: MenuPlacement): { left: number; top: number } {
  const below = anchor.bottom + MENU_GAP;
  const above = anchor.top - size.height - MENU_GAP;
  const fitsBelow = below + size.height <= viewport.height - MENU_MARGIN;
  const fitsAbove = above >= MENU_MARGIN;
  const preferred = placement === "above" ? fitsAbove || !fitsBelow : !fitsBelow && fitsAbove;
  const top = preferred ? above : below;
  return {
    left: Math.max(MENU_MARGIN, clamp(anchor.left, MENU_MARGIN, viewport.width - size.width - MENU_MARGIN)),
    top: Math.max(MENU_MARGIN, clamp(top, MENU_MARGIN, viewport.height - size.height - MENU_MARGIN)),
  };
}

export interface SaveLabel {
  text: string;
  failed: boolean;
}

export function saveLabel(state: SaveState): SaveLabel {
  if (state === "saving") return { text: "Saving…", failed: false };
  if (state === "failed") return { text: "Not saved", failed: true };
  return { text: "Saved", failed: false };
}

export interface Readout {
  square: string | null;
  coords: string;
}

export function readout(map: Pick<ChartMap, "imageKm" | "km">, point: Point): Readout {
  const origin = playableOrigin(map);
  return {
    square: gridSquare(map, point),
    coords: `${(point[0] - origin).toFixed(1)}, ${(point[1] - origin).toFixed(1)} km`,
  };
}
