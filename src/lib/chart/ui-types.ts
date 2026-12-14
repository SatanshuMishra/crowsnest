import type { Point, ShipClass, Side } from "./types";

export type ChartIconName =
  | "map"
  | "monitor"
  | "settings"
  | "pin"
  | "select"
  | "hand"
  | "ship"
  | "addShip"
  | "arrow"
  | "route"
  | "line"
  | "circle"
  | "area"
  | "text"
  | "ruler"
  | "laser"
  | "ink"
  | "eraser"
  | "marker"
  | "undo"
  | "redo"
  | "plus"
  | "minus"
  | "chevron"
  | "chevronDown"
  | "back"
  | "close"
  | "check"
  | "grid"
  | "caps"
  | "rings"
  | "eye"
  | "eyeOff"
  | "present"
  | "download"
  | "image"
  | "copy"
  | "trash"
  | "layers"
  | "folder"
  | "search"
  | "compass"
  | "page"
  | "pages"
  | "share"
  | "keyboard"
  | "more"
  | "turn"
  | "mirror"
  | "swap"
  | "heading"
  | "label"
  | "status"
  | "unspotted"
  | "target"
  | "attention"
  | "smoke"
  | "flag"
  | "palette"
  | "stroke"
  | "dash"
  | "front"
  | "plane"
  | "speed"
  | "clock"
  | "onion"
  | "group"
  | "rename"
  | "play"
  | "sidebarLeft"
  | "sidebarRight"
  | "refresh"
  | "enter";

export interface ShipGlyph {
  cls: ShipClass;
  side: Side;
}

export interface RadialItem {
  label: string;
  icon?: ChartIconName;
  glyph?: ShipGlyph;
  bearing?: number;
  swatch?: string;
  key?: string;
  checked?: boolean;
  disabled?: boolean;
  danger?: boolean;
  keep?: boolean;
  run?: () => void;
  children?: RadialItem[];
}

export interface RadialRequest {
  x: number;
  y: number;
  title: string;
  items: RadialItem[];
  pointerId: number | null;
  dragging: boolean;
  onClose?: () => void;
}

export interface ShipPickerRequest {
  at: Point | null;
  side: Side;
  cls: ShipClass | null;
  onPick: (shipId: string) => void;
}

export interface MapPickerRequest {
  planId: string | null;
}

export interface LabelRequest {
  elementId: string;
  at: Point;
}

export type ChartSheet = "share" | "open" | "shortcuts";
