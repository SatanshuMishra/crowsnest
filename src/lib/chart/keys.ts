import { CLASSES } from "./hulls";
import type { ChartTool, LayerName } from "./store.svelte";
import type { ShipClass, Side } from "./types";

export interface KeyPress {
  key: string;
  mod: boolean;
  shift: boolean;
  alt: boolean;
}

export interface KeyState {
  tool: ChartTool;
  present: boolean;
  side: Side;
}

export type KeyAction =
  | { kind: "undo" }
  | { kind: "redo" }
  | { kind: "copy" }
  | { kind: "cut" }
  | { kind: "paste" }
  | { kind: "copyImage" }
  | { kind: "duplicate" }
  | { kind: "selectAll" }
  | { kind: "newPlan" }
  | { kind: "nextPhase" }
  | { kind: "escape" }
  | { kind: "finishPath" }
  | { kind: "deleteBack" }
  | { kind: "delete" }
  | { kind: "nudge"; dx: number; dy: number }
  | { kind: "page"; delta: -1 | 1 }
  | { kind: "present"; on: boolean }
  | { kind: "boardMenu" }
  | { kind: "rotate"; degrees: number }
  | { kind: "zoom"; factor: number }
  | { kind: "fit" }
  | { kind: "shortcuts" }
  | { kind: "layer"; layer: LayerName }
  | { kind: "draftSide"; side: Side }
  | { kind: "shipClass"; cls: ShipClass }
  | { kind: "tool"; tool: ChartTool };

export const ZOOM_IN = 1.25;
export const ZOOM_OUT = 0.8;
export const TURN_STEP = 15;
export const NUDGE_KM = 0.1;
export const NUDGE_FAR_KM = 1;

export const TOOL_KEYS: Readonly<Record<string, ChartTool>> = {
  v: "select",
  h: "pan",
  s: "ship",
  a: "arrow",
  c: "curve",
  r: "route",
  l: "line",
  o: "circle",
  z: "area",
  t: "text",
  p: "marker",
  m: "ruler",
  k: "laser",
  d: "ink",
  e: "eraser",
};

export const PRESENT_TOOLS: ReadonlySet<ChartTool> = new Set<ChartTool>(["select", "laser", "ink", "eraser"]);

const lowered = (key: string): string => (key.length === 1 ? key.toLowerCase() : key);

function modAction(key: string, shift: boolean): KeyAction | null {
  switch (key) {
    case "z":
      return shift ? { kind: "redo" } : { kind: "undo" };
    case "y":
      return { kind: "redo" };
    case "c":
      return shift ? { kind: "copyImage" } : { kind: "copy" };
    case "x":
      return { kind: "cut" };
    case "v":
      return { kind: "paste" };
    case "d":
      return { kind: "duplicate" };
    case "a":
      return { kind: "selectAll" };
    case "n":
      return { kind: "newPlan" };
    case "Enter":
      return { kind: "nextPhase" };
    default:
      return null;
  }
}

function sideArrow(dx: -1 | 1, step: number, present: boolean): KeyAction {
  return present ? { kind: "page", delta: dx } : { kind: "nudge", dx: dx * step, dy: 0 };
}

function plainAction(key: string, press: KeyPress, state: KeyState): KeyAction | null {
  const step = press.shift ? NUDGE_FAR_KM : NUDGE_KM;
  switch (key) {
    case "Escape":
      return { kind: "escape" };
    case "Enter":
      return { kind: "finishPath" };
    case "Backspace":
      return { kind: "deleteBack" };
    case "Delete":
      return { kind: "delete" };
    case "ArrowLeft":
      return sideArrow(-1, step, state.present);
    case "ArrowRight":
      return sideArrow(1, step, state.present);
    case "ArrowUp":
      return { kind: "nudge", dx: 0, dy: -step };
    case "ArrowDown":
      return { kind: "nudge", dx: 0, dy: step };
    case "PageUp":
      return { kind: "page", delta: -1 };
    case "PageDown":
      return { kind: "page", delta: 1 };
    case "F5":
      return { kind: "present", on: true };
    case "F10":
      return press.shift ? { kind: "boardMenu" } : null;
    case "ContextMenu":
      return { kind: "boardMenu" };
    case "[":
      return { kind: "rotate", degrees: -TURN_STEP };
    case "]":
      return { kind: "rotate", degrees: TURN_STEP };
    case "+":
    case "=":
      return { kind: "zoom", factor: ZOOM_IN };
    case "-":
      return { kind: "zoom", factor: ZOOM_OUT };
    case "!":
      return { kind: "fit" };
    case "?":
      return { kind: "shortcuts" };
    case "g":
      return { kind: "layer", layer: "grid" };
    case "i":
      return { kind: "layer", layer: "ink" };
    case "f":
      return { kind: "present", on: !state.present };
    case "x":
      return state.tool === "ship" ? { kind: "draftSide", side: state.side === "ally" ? "enemy" : "ally" } : null;
    default:
      return null;
  }
}

function toolAction(key: string, press: KeyPress, state: KeyState): KeyAction | null {
  const tool = TOOL_KEYS[key];
  if (!tool || press.alt) return null;
  if (state.present && !PRESENT_TOOLS.has(tool)) return null;
  return { kind: "tool", tool };
}

export function keyAction(press: KeyPress, state: KeyState): KeyAction | null {
  const key = lowered(press.key);
  if (key === " ") return null;
  if (press.mod) return modAction(key, press.shift);
  const cls = state.tool === "ship" ? CLASSES.find((entry) => entry.key === key) : undefined;
  if (cls) return { kind: "shipClass", cls: cls.id };
  return plainAction(key, press, state) ?? toolAction(key, press, state);
}
