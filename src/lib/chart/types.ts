export type Point = [number, number];

export type ShipClass = "dd" | "ca" | "bb" | "cv" | "ss";
export type Side = "ally" | "enemy";
export type Team = 0 | 1;

export type ColorKey = "ink" | "ally" | "enemy" | "amber" | "violet" | "blue" | "laser";
export type InkColorKey = "laser" | "ink" | "ally" | "enemy" | "violet";
export type DashKey = "solid" | "dashed" | "dotted";
export type HeadKey = "none" | "end" | "both";
export type TextSize = "sm" | "md" | "lg";
export type MarkerIcon = "smoke" | "target" | "attention" | "flag" | "plane" | "eye";
export type ShipBuild = "concealed" | "stock";
export type ShipState = "active" | "unspotted";

export type RangeKindId =
  | "detect"
  | "air"
  | "main"
  | "torp"
  | "radar"
  | "hydro"
  | "subLoc"
  | "hydrophone"
  | "ping"
  | "airstrike";

export type CatalogState = "ready" | "noInstall" | "unreadable";
export type MapLayer = "land" | "water";

export interface ChartMap {
  id: string;
  name: string;
  imageKm: number;
  km: number;
}

export interface ChartCap {
  letter: string;
  x: number;
  y: number;
  r: number;
  base: boolean;
  team: number;
}

export interface ChartLayout {
  mapId: string;
  modeId: string;
  caps: ChartCap[];
}

export interface ChartShip {
  id: string;
  name: string;
  tier: number;
  cls: ShipClass;
  nation: string;
  conceal: number;
  air: number;
  speed: number | null;
  main: number | null;
  torp: number[];
  radar: number | null;
  hydro: number | null;
  hydroTorp: number | null;
  airstrike: number | null;
  subLoc: number | null;
  hydrophone: number | null;
  ping: number | null;
}

export interface ChartCatalog {
  build: number | null;
  state: CatalogState;
  maps: ChartMap[];
  layouts: ChartLayout[];
  ships: ChartShip[];
}

export interface ShipElement {
  id: string;
  kind: "ship";
  side: Side;
  cls: ShipClass;
  shipId: string | null;
  label: string;
  heading: number;
  x: number;
  y: number;
  rings: RangeKindId[];
  torpIndex?: number;
  size?: number;
  build: ShipBuild;
  state: ShipState;
}

export interface RouteElement {
  id: string;
  kind: "route";
  points: Point[];
  color: ColorKey;
  width: number;
  dash: DashKey;
  head: HeadKey;
  shipId: string | null;
  knots?: number;
}

export interface ArrowElement {
  id: string;
  kind: "arrow";
  a: Point;
  b: Point;
  control: Point | null;
  color: ColorKey;
  width: number;
  dash: DashKey;
  head: HeadKey;
}

export interface CircleElement {
  id: string;
  kind: "circle";
  c: Point;
  r: number;
  color: ColorKey;
  width: number;
  dash: DashKey;
  showRadius: boolean;
}

export interface AreaElement {
  id: string;
  kind: "area";
  points: Point[];
  color: ColorKey;
  dash: DashKey;
}

export interface TextElement {
  id: string;
  kind: "text";
  at: Point;
  text: string;
  color: ColorKey;
  size: TextSize;
}

export interface MarkerElement {
  id: string;
  kind: "marker";
  at: Point;
  icon: MarkerIcon;
  color: ColorKey;
}

export type PlanElement =
  | ShipElement
  | RouteElement
  | ArrowElement
  | CircleElement
  | AreaElement
  | TextElement
  | MarkerElement;

export type ElementKind = PlanElement["kind"];

export interface InkStroke {
  id: string;
  points: Point[];
  color: InkColorKey;
  width: number;
}

export interface Page {
  id: string;
  name: string;
  clock: string;
  notes?: string;
  elements: PlanElement[];
  ink: InkStroke[];
}

export interface Plan {
  id: string;
  name: string;
  mapId: string;
  modeId: string;
  team: Team;
  pageIds: string[];
  updatedAt: number;
}

export interface PlanGroup {
  id: string;
  name: string;
  collapsed: boolean;
  planIds: string[];
}

export const LIBRARY_VERSION = 1;

export interface Library {
  version: typeof LIBRARY_VERSION;
  groups: PlanGroup[];
  plans: Record<string, Plan>;
  pages: Record<string, Page>;
}
