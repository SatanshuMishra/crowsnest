import type { BoardView } from "./board.svelte";
import { shipById, speedOf } from "./catalog.svelte";
import { centreOf, cloneElements, rotatedAbout, translated } from "./elements";
import { bearing, controlFromMidpoint, distance, lerpPoint, simplify, snapToAngle, uid } from "./geometry";
import {
  clampToSquare,
  elementTouches,
  DEFAULT_HEADING,
  ERASER_PX,
  isShip,
  LASER_HOLD_MS,
  laserFade,
  marqueeHits,
  pad3,
  shipCaption,
  SNAP_REACH_PX,
  strokeTouches,
  type HandleRef,
  type Ruler,
} from "./render";
import { isDrawTool, type ChartStore, type ChartTool } from "./store.svelte";
import type {
  ArrowElement,
  AreaElement,
  ChartCap,
  CircleElement,
  InkColorKey,
  InkStroke,
  MarkerElement,
  PlanElement,
  Point,
  RouteElement,
  ShipClass,
  ShipElement,
  Side,
  TextElement,
} from "./types";

export interface BoardViewport {
  readonly view: BoardView;
  panBy(dx: number, dy: number): void;
}

export interface BoardHit {
  id: string | null;
  handle: HandleRef | null;
}

export const NO_HIT: BoardHit = { id: null, handle: null };

export interface PointerInput {
  client: Point;
  world: Point;
  button: number;
  shift: boolean;
  alt: boolean;
  mod: boolean;
  hit: BoardHit;
}

export type PressResult = "none" | "pan" | "tool";

export interface TextEdit {
  id: string;
  isNew: boolean;
}

export interface LaserTrail {
  strokes: Point[][];
  dot: Point | null;
  fade: number;
}

export interface DraftBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface ShipGhost {
  at: Point;
  cls: ShipClass;
  side: Side;
  heading: number;
  size: number;
  name: string | null;
}

export interface DraftModel {
  marquee: DraftBox | null;
  segment: [Point, Point] | null;
  circle: { c: Point; r: number } | null;
  ruler: Ruler | null;
  bend: { a: Point; b: Point; control: Point } | null;
  path: { points: Point[]; closed: boolean } | null;
  turns: Point[];
  ink: { d: string; color: InkColorKey; width: number } | null;
  ghost: ShipGhost | null;
  eraser: Point | null;
  markerRing: Point | null;
  snap: Point | null;
}

export const EMPTY_DRAFT: DraftModel = {
  marquee: null,
  segment: null,
  circle: null,
  ruler: null,
  bend: null,
  path: null,
  turns: [],
  ink: null,
  ghost: null,
  eraser: null,
  markerRing: null,
  snap: null,
};

export const TOOL_HINTS: Readonly<Record<ChartTool, string>> = {
  select: "Click to select, drag to move. Drag empty water to box-select. Right-click anything for its menu.",
  pan: "Drag to move the map. Scroll to zoom.",
  ship: "Click to place. Keys 1 to 5 change class, X swaps side, Esc stops.",
  arrow: "Drag from start to end, or click twice. Shift keeps 15° steps.",
  curve: "Drag the ends, then move to bend and click.",
  line: "Drag from start to end, or click twice.",
  route: "Click each turn. Double-click or Enter to finish, Backspace removes the last turn.",
  area: "Click each corner. Click the first corner or press Enter to close.",
  circle: "Drag from the centre outward. Start on a ship to centre on it.",
  text: "Click where the note goes.",
  marker: "Click to drop the marker. Pick another in the tool bar.",
  ruler: "Drag between two points, or click twice. Ends snap to ships and caps; Alt stops snapping.",
  laser: "Hold to point. The trail fades on its own and is never saved.",
  ink: "Draw over the plan. Ink sits on its own layer and never changes the plan.",
  eraser: "Drag across ink or drawings to erase them. Ships stay.",
};

type SegmentTool = "arrow" | "line" | "curve" | "circle" | "ruler";
type PathTool = "route" | "area";

const SEGMENT_TOOLS: ReadonlySet<ChartTool> = new Set<ChartTool>(["arrow", "line", "curve", "circle", "ruler"]);
const SNAPPING_TOOLS: ReadonlySet<ChartTool> = new Set<ChartTool>(["arrow", "line", "curve", "circle", "ruler", "route"]);
const DRAG_THRESHOLD_PX = 4;
const LASER_TRAILS_KEPT = 6;

interface SnapTarget {
  point: Point;
  ship: ShipElement | null;
  cap: ChartCap | null;
}

interface Snapped {
  point: Point;
  target: SnapTarget | null;
}

interface Drag {
  startClient: Point;
  moved: boolean;
}

interface MoveGesture extends Drag {
  kind: "move";
  start: Point;
  originals: ReadonlyMap<string, PlanElement>;
  begun: boolean;
  alt: boolean;
}

interface HandleGesture extends Drag {
  kind: "handle";
  ref: HandleRef;
  begun: boolean;
  heading: number | null;
}

interface TurnGesture extends Drag {
  kind: "turn";
  centre: Point;
  from: number;
  originals: ReadonlyMap<string, PlanElement>;
  begun: boolean;
  turned: number;
}

interface MarqueeGesture extends Drag {
  kind: "marquee";
  start: Point;
  additive: boolean;
}

interface SegmentGesture extends Drag {
  kind: "segment";
  tool: SegmentTool;
  a: Point;
  knots: number | null;
}

type Gesture =
  | { kind: "pan"; last: Point }
  | MoveGesture
  | HandleGesture
  | TurnGesture
  | MarqueeGesture
  | SegmentGesture
  | { kind: "laser" }
  | { kind: "ink"; points: Point[]; d: string }
  | { kind: "erase" }
  | { kind: "text"; id: string };

type DragGesture = Extract<Gesture, Drag>;

type Pending = { kind: SegmentTool; a: Point; knots: number | null } | { kind: "curve-bend"; a: Point; b: Point };

interface PathDraft {
  kind: PathTool;
  points: Point[];
  attach: ShipElement | null;
}

interface HandleEdit {
  element: PlanElement;
  snap: SnapTarget | null;
  heading: number | null;
}

const isSegmentTool = (tool: ChartTool): tool is SegmentTool => SEGMENT_TOOLS.has(tool);
const pendingTool = (pending: Pending): ChartTool => (pending.kind === "curve-bend" ? "curve" : pending.kind);
const toolPatch = (tool: ChartTool) => (isDrawTool(tool) ? { tool, lastDraw: tool } : { tool });
const moveTo = (point: Point): string => `M${point[0]} ${point[1]}`;
const lineTo = (point: Point): string => `L${point[0]} ${point[1]}`;
const defaultClock = (): number => (typeof performance === "undefined" ? Date.now() : performance.now());

export class BoardTools {
  readonly #store: ChartStore;
  readonly #viewport: BoardViewport;
  readonly #now: () => number;
  #gesture = $state.raw<Gesture | null>(null);
  #path = $state.raw<PathDraft | null>(null);
  #pending = $state.raw<Pending | null>(null);
  #pointer = $state.raw<Point | null>(null);
  #world = $state.raw<Point | null>(null);
  #inside = $state(false);
  #shift = $state(false);
  #alt = $state(false);
  #snap = $state.raw<SnapTarget | null>(null);
  #hoverId = $state<string | null>(null);
  #space = $state(false);
  #rulers = $state.raw<Ruler[]>([]);
  #editing = $state.raw<TextEdit | null>(null);
  #laserStrokes = $state.raw<Point[][]>([]);
  #laserDot = $state.raw<Point | null>(null);
  #laserFade = $state(1);
  #lastLaserMove = 0;
  #laserRunning = false;

  constructor(store: ChartStore, viewport: BoardViewport, now: () => number = defaultClock) {
    this.#store = store;
    this.#viewport = viewport;
    this.#now = now;
  }

  get pointer(): Point | null {
    return this.#pointer;
  }

  get hoverId(): string | null {
    return this.#hoverId;
  }

  get space(): boolean {
    return this.#space;
  }

  get panning(): boolean {
    return this.#gesture?.kind === "pan";
  }

  get rulers(): Ruler[] {
    return this.#rulers;
  }

  get editing(): TextEdit | null {
    return this.#editing;
  }

  get busy(): boolean {
    return Boolean(this.#gesture || this.#livePath() || this.#livePending());
  }

  get laser(): LaserTrail {
    const showDot = this.#store.ui.tool === "laser" && this.#inside;
    return {
      strokes: this.#laserStrokes.filter((stroke) => stroke.length > 1),
      dot: showDot ? this.#laserDot : null,
      fade: this.#laserFade,
    };
  }

  get hint(): string {
    const gesture = this.#gesture;
    if (gesture?.kind === "handle" && gesture.heading !== null) {
      return `Heading ${pad3(gesture.heading)}°. Hold Shift for 15° steps.`;
    }
    if (gesture?.kind === "turn" && gesture.begun) return turnHint(gesture.turned);
    const pending = this.#livePending();
    if (pending?.kind === "curve-bend") return "Move to bend the arrow, then click.";
    if (pending) return "Click the second point. Esc cancels.";
    const path = this.#livePath();
    if (path?.kind === "area") return "Click the first corner or press Enter to close.";
    if (path) {
      const count = path.points.length;
      const caption = path.attach ? shipCaption(path.attach, this.#store.catalog.index) || "this ship" : null;
      const timed = caption ? `, timed for ${caption}` : "";
      return `${count} ${count === 1 ? "turn" : "turns"}. Double-click or Enter to finish${timed}.`;
    }
    return TOOL_HINTS[this.#store.ui.tool];
  }

  get draft(): DraftModel {
    const p = this.#pointer;
    if (!p) return EMPTY_DRAFT;
    const tool = this.#store.ui.tool;
    const gesture = this.#gesture;
    const pending = this.#livePending();
    const path = this.#livePath();
    const segmentFrom = gesture?.kind === "segment" ? gesture.a : pending && pending.kind !== "curve-bend" ? pending.a : null;
    const live = segmentFrom ? this.#snapPoint(this.#angle(segmentFrom, p, this.#shift), this.#alt).point : null;
    const knots = gesture?.kind === "segment" ? gesture.knots : pending && pending.kind !== "curve-bend" ? pending.knots : null;
    const lastTurn = path?.points.at(-1);
    const hovering = this.#inside && !gesture;
    return {
      marquee: gesture?.kind === "marquee" && gesture.moved ? boxOf(gesture.start, this.#world ?? p) : null,
      segment: segmentFrom && live && (tool === "arrow" || tool === "line" || tool === "curve") ? [segmentFrom, live] : null,
      circle: segmentFrom && live && tool === "circle" ? { c: segmentFrom, r: distance(segmentFrom, live) } : null,
      ruler: segmentFrom && live && tool === "ruler" ? { a: segmentFrom, b: live, knots } : null,
      bend: pending?.kind === "curve-bend" ? { a: pending.a, b: pending.b, control: controlFromMidpoint(pending.a, pending.b, p) } : null,
      path: path && lastTurn ? { points: [...path.points, this.#angle(lastTurn, p, this.#shift)], closed: path.kind === "area" } : null,
      turns: path?.points ?? [],
      ink: gesture?.kind === "ink" ? this.#inkDraft(gesture) : null,
      ghost: tool === "ship" && hovering ? this.#ghostAt(p) : null,
      eraser: tool === "eraser" && this.#inside ? p : null,
      markerRing: tool === "marker" && hovering ? p : null,
      snap: (SNAPPING_TOOLS.has(tool) || gesture?.kind === "handle") && this.#snap ? this.#snap.point : null,
    };
  }

  #inkDraft(gesture: { points: Point[]; d: string }): DraftModel["ink"] {
    const style = this.#store.ui.style;
    const d = gesture.points.length === 1 ? `${gesture.d}l0.0001 0` : gesture.d;
    return { d, color: style.inkColor, width: style.inkWidth };
  }

  #ghostAt(point: Point): ShipGhost {
    const draft = this.#store.ui.draft;
    return {
      at: point,
      cls: draft.cls,
      side: draft.side,
      heading: DEFAULT_HEADING,
      size: draft.size,
      name: shipById(this.#store.catalog.index, draft.shipId)?.name ?? null,
    };
  }

  press(input: PointerInput): PressResult {
    if (!this.#track(input) || input.button === 2) return "none";
    if (input.button === 1 || this.#space || this.#store.ui.tool === "pan") {
      this.#gesture = { kind: "pan", last: input.client };
      return "pan";
    }
    if (input.button !== 0) return "none";
    this.#down(input);
    return "tool";
  }

  move(input: PointerInput): void {
    if (!this.#track(input)) return;
    const gesture = this.#gesture;
    if (!gesture) {
      this.#hover(input);
      return;
    }
    switch (gesture.kind) {
      case "pan":
        this.#viewport.panBy(input.client[0] - gesture.last[0], input.client[1] - gesture.last[1]);
        this.#gesture = { ...gesture, last: input.client };
        return;
      case "move":
        this.#moveSelection(gesture, input);
        return;
      case "handle":
        this.#moveHandle(gesture, input);
        return;
      case "turn":
        this.#turnSelection(gesture, input);
        return;
      case "marquee":
        this.#dragged(gesture, input);
        return;
      case "segment":
        this.#dragged(gesture, input);
        this.#snap = this.#snapPoint(this.#angle(gesture.a, this.#here(), input.shift), input.alt).target;
        return;
      case "laser":
        this.#extendLaser(this.#here());
        return;
      case "ink":
        this.#extendInk(gesture, this.#here());
        return;
      case "erase":
        this.#eraseAt(this.#here());
        return;
      case "text":
        return;
    }
  }

  release(input: PointerInput): void {
    const gesture = this.#gesture;
    if (!gesture) return;
    this.#track(input);
    this.#gesture = null;
    switch (gesture.kind) {
      case "move":
      case "handle":
      case "turn":
        if (gesture.begun) this.#store.end();
        this.#snap = null;
        return;
      case "marquee":
        this.#finishMarquee(gesture, input);
        return;
      case "segment":
        if (gesture.moved) this.#finishSegment(input, gesture.a, gesture.knots);
        else this.#pending = { kind: gesture.tool, a: gesture.a, knots: gesture.knots };
        return;
      case "ink":
        this.#commitInk(gesture.points);
        return;
      case "erase":
        this.#store.end();
        return;
      case "text":
        this.#editing = { id: gesture.id, isNew: true };
        return;
      case "pan":
      case "laser":
        return;
    }
  }

  doubleClick(input: PointerInput): ShipElement | null {
    const tool = this.#store.ui.tool;
    if (tool === "route" || tool === "area") {
      this.finishPath();
      return null;
    }
    if (tool !== "select") return null;
    const handle = input.hit.handle;
    if (handle) {
      this.#dropHandle(handle);
      return null;
    }
    const element = input.hit.id ? this.#store.elementById(input.hit.id) : null;
    if (element?.kind === "text") this.#editing = { id: element.id, isNew: false };
    return element?.kind === "ship" ? element : null;
  }

  leave(): void {
    if (this.#gesture) return;
    this.#inside = false;
    this.#laserDot = null;
    this.#hoverId = null;
    this.#snap = null;
  }

  setSpace(held: boolean): void {
    this.#space = held;
  }

  toolChanged(tool: ChartTool): void {
    const path = this.#path;
    const pending = this.#pending;
    this.#path = path?.kind === tool ? path : null;
    this.#pending = pending && pendingTool(pending) === tool ? pending : null;
    this.#hoverId = null;
    this.#snap = null;
  }

  finishPath(): boolean {
    const path = this.#livePath();
    if (!path) return false;
    this.#path = null;
    this.#commitPath(path);
    return true;
  }

  popPathPoint(): boolean {
    const path = this.#livePath();
    if (!path) return false;
    const points = path.points.slice(0, -1);
    this.#path = points.length ? { ...path, points } : null;
    return true;
  }

  cancelGesture(): boolean {
    const busy = this.busy;
    const gesture = this.#gesture;
    if (gesture?.kind === "move" || gesture?.kind === "handle" || gesture?.kind === "turn" || gesture?.kind === "erase") {
      this.#store.end();
    }
    this.#gesture = null;
    this.#path = null;
    this.#pending = null;
    this.#snap = null;
    return busy;
  }

  clearRulers(): boolean {
    const had = this.#rulers.length > 0;
    this.#rulers = [];
    return had;
  }

  setRulers(rulers: Ruler[]): void {
    this.#rulers = rulers;
  }

  keepLastRuler(): void {
    if (this.#rulers.length > 1) this.#rulers = this.#rulers.slice(-1);
  }

  startRouteFrom(shipId: string): void {
    const ship = this.#store.elementById(shipId);
    if (ship?.kind !== "ship") return;
    this.#store.setUi(toolPatch("route"));
    this.#path = { kind: "route", points: [[ship.x, ship.y]], attach: ship };
  }

  finishText(text: string, commit: boolean): void {
    const edit = this.#editing;
    if (!edit) return;
    this.#editing = null;
    const value = text.trim();
    if (commit && value) {
      this.#store.updateElements([edit.id], (element) => (element.kind === "text" ? { ...element, text: value } : element));
      if (edit.isNew) this.#store.setUi({ tool: "select" });
      return;
    }
    if (edit.isNew || commit) this.#store.removeElements([edit.id]);
  }

  tickLaser(now: number = this.#now()): boolean {
    const fade = laserFade(now - this.#lastLaserMove);
    if (fade <= 0 && this.#gesture?.kind !== "laser") this.#laserStrokes = [];
    this.#laserFade = fade;
    return this.#laserStrokes.length > 0;
  }

  #track(input: PointerInput): boolean {
    const map = this.#store.currentMap;
    if (!map || !this.#store.page) return false;
    this.#pointer = clampToSquare(input.world, map.imageKm);
    this.#world = input.world;
    this.#inside = true;
    this.#shift = input.shift;
    this.#alt = input.alt;
    return true;
  }

  #here(): Point {
    return this.#pointer ?? [0, 0];
  }

  #px(value: number): number {
    return value / this.#viewport.view.k;
  }

  #angle(origin: Point, point: Point, shift: boolean): Point {
    return shift ? snapToAngle(origin, point, 15) : point;
  }

  #livePath(): PathDraft | null {
    const path = this.#path;
    return path && path.kind === this.#store.ui.tool ? path : null;
  }

  #livePending(): Pending | null {
    const pending = this.#pending;
    return pending && pendingTool(pending) === this.#store.ui.tool ? pending : null;
  }

  #snapTargets(): SnapTarget[] {
    const layers = this.#store.ui.layers;
    const ships = this.#store.elements
      .filter(isShip)
      .filter((ship) => layers.enemies || ship.side !== "enemy")
      .map((ship): SnapTarget => ({ point: [ship.x, ship.y], ship, cap: null }));
    const caps = layers.caps
      ? this.#store.currentMode.caps.map((cap): SnapTarget => ({ point: [cap.x, cap.y], ship: null, cap }))
      : [];
    return [...ships, ...caps];
  }

  #snapPoint(point: Point, alt: boolean): Snapped {
    if (alt) return { point, target: null };
    const reach = this.#px(SNAP_REACH_PX);
    const best = this.#snapTargets()
      .map((target) => ({ target, gap: distance(point, target.point) }))
      .filter((entry) => entry.gap <= reach)
      .sort((a, b) => a.gap - b.gap)[0];
    return best ? { point: best.target.point, target: best.target } : { point, target: null };
  }

  #dragged<G extends DragGesture>(gesture: G, input: PointerInput): G {
    if (gesture.moved) return gesture;
    const travel = Math.hypot(input.client[0] - gesture.startClient[0], input.client[1] - gesture.startClient[1]);
    if (travel < DRAG_THRESHOLD_PX) return gesture;
    const next = { ...gesture, moved: true };
    this.#gesture = next;
    return next;
  }

  #down(input: PointerInput): void {
    const tool = this.#store.ui.tool;
    const point = this.#here();
    switch (tool) {
      case "select":
        this.#selectDown(input);
        return;
      case "ship":
        this.#placeShip(point);
        return;
      case "arrow":
      case "line":
      case "curve":
      case "circle":
      case "ruler":
        this.#segmentDown(input, tool);
        return;
      case "route":
      case "area":
        this.#pathDown(input, tool);
        return;
      case "text":
        this.#startText(point);
        return;
      case "marker":
        this.#dropMarker(point);
        return;
      case "laser":
        this.#laserDown(point);
        return;
      case "ink":
        this.#gesture = { kind: "ink", points: [point], d: moveTo(point) };
        return;
      case "eraser":
        this.#store.begin();
        this.#gesture = { kind: "erase" };
        this.#eraseAt(point);
        return;
      case "pan":
        return;
    }
  }

  #selectDown(input: PointerInput): void {
    const { handle, id } = input.hit;
    if (handle?.type === "turn") {
      this.#beginTurn(input);
      return;
    }
    if (handle) {
      if (!this.#store.elementById(handle.id)) return;
      this.#gesture = { kind: "handle", ref: handle, startClient: input.client, moved: false, begun: false, heading: null };
      return;
    }
    if (!id) {
      this.#gesture = { kind: "marquee", start: input.world, startClient: input.client, additive: input.shift, moved: false };
      return;
    }
    const current = this.#store.ui.selection;
    if (input.shift || input.mod) {
      const next = current.includes(id) ? current.filter((entry) => entry !== id) : [...current, id];
      this.#store.setUi({ selection: next });
      if (next.includes(id)) this.#beginMove(input, next);
      return;
    }
    const ids = current.includes(id) ? current : [id];
    if (!current.includes(id)) this.#store.setUi({ selection: ids });
    this.#beginMove(input, ids);
  }

  #beginMove(input: PointerInput, ids: readonly string[]): void {
    const chosen = new Set(ids);
    const originals = new Map(
      this.#store.elements.filter((element) => chosen.has(element.id)).map((element) => [element.id, element]),
    );
    this.#gesture = {
      kind: "move",
      start: this.#here(),
      startClient: input.client,
      originals,
      moved: false,
      begun: false,
      alt: input.alt,
    };
  }

  #moveSelection(gesture: MoveGesture, input: PointerInput): void {
    const dragged = this.#dragged(gesture, input);
    if (!dragged.moved) return;
    const live = dragged.begun ? dragged : this.#startMove(dragged);
    const here = this.#here();
    const raw: Point = [here[0] - live.start[0], here[1] - live.start[1]];
    const [dx, dy]: Point = input.shift ? (Math.abs(raw[0]) > Math.abs(raw[1]) ? [raw[0], 0] : [0, raw[1]]) : raw;
    const originals = live.originals;
    this.#store.editPage((page) => ({
      ...page,
      elements: page.elements.map((element) => {
        const original = originals.get(element.id);
        return original ? translated(original, dx, dy) : element;
      }),
    }));
  }

  #beginTurn(input: PointerInput): void {
    const list = this.#store.selected;
    const centre = centreOf(list);
    if (!centre) return;
    this.#gesture = {
      kind: "turn",
      centre,
      from: bearing(centre, this.#here()),
      originals: new Map(list.map((element) => [element.id, element])),
      startClient: input.client,
      moved: false,
      begun: false,
      turned: 0,
    };
  }

  #turnSelection(gesture: TurnGesture, input: PointerInput): void {
    const dragged = this.#dragged(gesture, input);
    if (!dragged.moved) return;
    if (!dragged.begun) this.#store.begin();
    const step = input.shift ? 15 : 5;
    const turned = Math.round(signedDegrees(bearing(dragged.centre, this.#here()) - dragged.from) / step) * step;
    const { originals, centre } = dragged;
    this.#store.editPage((page) => ({
      ...page,
      elements: page.elements.map((element) => {
        const original = originals.get(element.id);
        return original ? rotatedAbout(original, centre, turned) : element;
      }),
    }));
    this.#gesture = { ...dragged, begun: true, turned };
  }

  #startMove(gesture: MoveGesture): MoveGesture {
    this.#store.begin();
    const copies = gesture.alt ? cloneElements([...gesture.originals.values()]) : [];
    if (copies.length) this.#store.addElements(copies, { select: true });
    const originals = copies.length ? new Map(copies.map((element) => [element.id, element])) : gesture.originals;
    const next: MoveGesture = { ...gesture, begun: true, originals };
    this.#gesture = next;
    return next;
  }

  #moveHandle(gesture: HandleGesture, input: PointerInput): void {
    const dragged = this.#dragged(gesture, input);
    if (!dragged.moved) return;
    const live = dragged.begun ? dragged : this.#startHandle(dragged);
    const element = this.#store.elementById(live.ref.id);
    const edit = element ? this.#handleEdit(element, live.ref, input) : null;
    if (!edit) return;
    this.#store.updateElements([live.ref.id], () => edit.element);
    this.#snap = edit.snap;
    if (edit.heading !== null) this.#gesture = { ...live, heading: edit.heading };
  }

  #startHandle(gesture: HandleGesture): HandleGesture {
    this.#store.begin();
    const { id, type, index } = gesture.ref;
    if (type === "insert") {
      const point = this.#here();
      this.#store.updateElements([id], (element) =>
        element.kind === "route" || element.kind === "area"
          ? { ...element, points: [...element.points.slice(0, index), point, ...element.points.slice(index)] }
          : element,
      );
    }
    const ref: HandleRef = type === "insert" ? { id, type: "point", index } : gesture.ref;
    const next: HandleGesture = { ...gesture, begun: true, ref };
    this.#gesture = next;
    return next;
  }

  #handleEdit(element: PlanElement, ref: HandleRef, input: PointerInput): HandleEdit | null {
    const here = this.#here();
    const plain = (next: PlanElement): HandleEdit => ({ element: next, snap: null, heading: null });
    if (ref.type === "rotate" && element.kind === "ship") {
      const step = input.shift ? 15 : 5;
      const heading = (Math.round(bearingOf(element, here) / step) * step) % 360;
      return { element: { ...element, heading }, snap: null, heading };
    }
    if ((ref.type === "a" || ref.type === "b") && element.kind === "arrow") {
      const other = ref.type === "a" ? element.b : element.a;
      const snapped = this.#snapPoint(this.#angle(other, here, input.shift), input.alt);
      const moved: ArrowElement = ref.type === "a" ? { ...element, a: snapped.point } : { ...element, b: snapped.point };
      return { element: moved, snap: snapped.target, heading: null };
    }
    if (ref.type === "bend" && element.kind === "arrow") {
      return plain({ ...element, control: controlFromMidpoint(element.a, element.b, here) });
    }
    if (ref.type === "point" && (element.kind === "route" || element.kind === "area")) {
      const points = element.points.map((point, index) => (index === ref.index ? here : point));
      const detach = element.kind === "route" && ref.index === 0 && element.shipId !== null;
      return plain(detach ? { ...element, points, shipId: null } : { ...element, points });
    }
    if (ref.type === "radius" && element.kind === "circle") {
      return plain({ ...element, r: Math.max(this.#px(6), distance(element.c, here)) });
    }
    return null;
  }

  #dropHandle(handle: HandleRef): void {
    const element = this.#store.elementById(handle.id);
    if (handle.type === "bend" && element?.kind === "arrow") {
      this.#store.updateElements([element.id], () => ({ ...element, control: null }));
      return;
    }
    if (handle.type !== "point" || !(element?.kind === "route" || element?.kind === "area")) return;
    const least = element.kind === "area" ? 3 : 2;
    if (element.points.length <= least) return;
    const points = element.points.filter((_, index) => index !== handle.index);
    this.#store.updateElements([element.id], () => ({ ...element, points }));
  }

  #finishMarquee(gesture: MarqueeGesture, input: PointerInput): void {
    const dragged = this.#dragged(gesture, input);
    this.#gesture = null;
    if (!dragged.moved) {
      if (!dragged.additive) this.#store.setUi({ selection: [] });
      return;
    }
    const hits = marqueeHits(this.#store.elements, dragged.start, input.world, this.#store.ui.layers.enemies);
    const next = dragged.additive ? [...new Set([...this.#store.ui.selection, ...hits])] : hits;
    this.#store.setUi({ selection: next });
  }

  #segmentDown(input: PointerInput, tool: SegmentTool): void {
    const pending = this.#livePending();
    if (pending?.kind === "curve-bend") {
      this.#pending = null;
      this.#commitCurve(pending.a, pending.b, this.#here());
      return;
    }
    if (pending?.kind === tool) {
      this.#pending = null;
      this.#finishSegment(input, pending.a, pending.knots);
      return;
    }
    const snapped = this.#snapPoint(this.#here(), input.alt);
    const ship = tool === "ruler" ? (snapped.target?.ship ?? null) : null;
    this.#gesture = {
      kind: "segment",
      tool,
      a: snapped.point,
      knots: ship ? speedOf(this.#store.catalog.index, ship) : null,
      startClient: input.client,
      moved: false,
    };
  }

  #finishSegment(input: PointerInput, a: Point, knots: number | null): void {
    const tool = this.#store.ui.tool;
    const b = this.#snapPoint(this.#angle(a, this.#here(), input.shift), input.alt).point;
    if (tool === "curve") {
      this.#pending = { kind: "curve-bend", a, b };
      return;
    }
    if (tool === "circle") {
      this.#commitCircle(a, distance(a, b));
      return;
    }
    if (tool === "ruler") {
      this.#commitRuler({ a, b, knots });
      return;
    }
    if (tool === "arrow" || tool === "line") this.#commitSegment(tool, a, b, null);
  }

  #commitSegment(tool: "arrow" | "line", a: Point, b: Point, control: Point | null): void {
    if (distance(a, b) < this.#px(4)) return;
    const style = this.#store.ui.style;
    const arrow: ArrowElement = {
      id: uid("a"),
      kind: "arrow",
      a,
      b,
      control,
      color: style.color,
      width: style.width,
      dash: style.dash,
      head: tool === "line" ? "none" : style.head,
    };
    this.#store.addElements([arrow], { select: false });
  }

  #commitCurve(a: Point, b: Point, bend: Point): void {
    const straight = distance(bend, lerpPoint(a, b, 0.5)) < this.#px(4);
    this.#commitSegment("arrow", a, b, straight ? null : controlFromMidpoint(a, b, bend));
  }

  #commitCircle(c: Point, r: number): void {
    if (r < this.#px(4)) return;
    const style = this.#store.ui.style;
    const circle: CircleElement = { id: uid("c"), kind: "circle", c, r, color: style.color, width: 2, dash: style.dash, showRadius: true };
    this.#store.addElements([circle], { select: false });
  }

  #commitRuler(ruler: Ruler): void {
    if (distance(ruler.a, ruler.b) < this.#px(3)) return;
    this.#rulers = this.#store.ui.keepRulers ? [...this.#rulers, ruler] : [ruler];
  }

  #pathDown(input: PointerInput, tool: PathTool): void {
    const snapped = this.#snapPoint(this.#here(), input.alt);
    const path = this.#livePath();
    const last = path?.points.at(-1);
    const first = path?.points[0];
    if (!path || !last || !first) {
      this.#path = { kind: tool, points: [snapped.point], attach: tool === "route" ? (snapped.target?.ship ?? null) : null };
      return;
    }
    const point = this.#angle(last, snapped.point, input.shift);
    if (tool === "area" && path.points.length >= 3 && distance(point, first) < this.#px(10)) {
      this.finishPath();
      return;
    }
    this.#path = { ...path, points: [...path.points, point] };
  }

  #commitPath(path: PathDraft): void {
    const gap = this.#px(3);
    const points = path.points.filter((point, index) => {
      const before = path.points[index - 1];
      return !before || distance(point, before) > gap;
    });
    const style = this.#store.ui.style;
    if (path.kind === "route") {
      if (points.length < 2) return;
      const route: RouteElement = {
        id: uid("r"),
        kind: "route",
        points,
        color: path.attach ? path.attach.side : style.color,
        width: style.width,
        dash: style.dash,
        head: style.head === "none" ? "end" : style.head,
        shipId: path.attach?.id ?? null,
      };
      this.#store.addElements([route], { select: false });
      return;
    }
    if (points.length < 3) return;
    const area: AreaElement = { id: uid("z"), kind: "area", points, color: style.color === "ink" ? "amber" : style.color, dash: "dashed" };
    this.#store.addElements([area], { select: false });
  }

  #placeShip(point: Point): void {
    const draft = this.#store.ui.draft;
    const ship: ShipElement = {
      id: uid("s"),
      kind: "ship",
      side: draft.side,
      cls: draft.cls,
      shipId: draft.shipId,
      label: "",
      heading: DEFAULT_HEADING,
      x: point[0],
      y: point[1],
      rings: [],
      size: draft.size,
      build: "concealed",
      state: "active",
    };
    this.#store.addElements([ship], { select: draft.oneShot });
    if (draft.oneShot) this.#store.setUi({ tool: "select", draft: { ...draft, oneShot: false } });
  }

  #startText(point: Point): void {
    const style = this.#store.ui.style;
    const note: TextElement = { id: uid("t"), kind: "text", at: point, text: "", color: style.color, size: style.textSize };
    this.#store.addElements([note], { select: true });
    this.#gesture = { kind: "text", id: note.id };
  }

  #dropMarker(point: Point): void {
    const style = this.#store.ui.style;
    const marker: MarkerElement = { id: uid("m"), kind: "marker", at: point, icon: style.marker, color: style.color };
    this.#store.addElements([marker], { select: false });
  }

  #laserDown(point: Point): void {
    this.#laserStrokes = [...this.#laserStrokes.slice(-LASER_TRAILS_KEPT), [point]];
    this.#lastLaserMove = this.#now();
    this.#laserFade = 1;
    this.#gesture = { kind: "laser" };
    this.#kickLaser();
  }

  #extendLaser(point: Point): void {
    const strokes = this.#laserStrokes;
    const last = strokes.at(-1) ?? [];
    this.#laserStrokes = [...strokes.slice(0, -1), [...last, point]];
    this.#lastLaserMove = this.#now();
    this.#laserFade = 1;
    this.#laserDot = point;
  }

  #kickLaser(): void {
    if (this.#laserRunning || typeof requestAnimationFrame !== "function") return;
    this.#laserRunning = true;
    const step = (): void => {
      if (this.tickLaser()) requestAnimationFrame(step);
      else this.#laserRunning = false;
    };
    requestAnimationFrame(step);
  }

  #extendInk(gesture: { kind: "ink"; points: Point[]; d: string }, point: Point): void {
    const last = gesture.points.at(-1);
    if (last && distance(last, point) < this.#px(1.5)) return;
    this.#gesture = { ...gesture, points: [...gesture.points, point], d: gesture.d + lineTo(point) };
  }

  #commitInk(points: readonly Point[]): void {
    const style = this.#store.ui.style;
    const stroke: InkStroke = { id: uid("i"), points: simplify(points, this.#px(1.2)), color: style.inkColor, width: style.inkWidth };
    this.#store.editPage((page) => ({ ...page, ink: [...page.ink, stroke] }));
    const layers = this.#store.ui.layers;
    if (!layers.ink) this.#store.setUi({ layers: { ...layers, ink: true } });
  }

  #eraseAt(point: Point): void {
    const page = this.#store.page;
    if (!page) return;
    const k = this.#viewport.view.k;
    const reach = this.#px(ERASER_PX);
    const doomed = new Set(page.elements.filter((element) => elementTouches(element, point, reach, k)).map((element) => element.id));
    const inkShown = this.#store.ui.layers.ink;
    const wiped = new Set(inkShown ? page.ink.filter((stroke) => strokeTouches(stroke, point, reach, k)).map((stroke) => stroke.id) : []);
    if (!doomed.size && !wiped.size) return;
    this.#store.editPage((target) => ({
      ...target,
      elements: target.elements.filter((element) => !doomed.has(element.id)),
      ink: target.ink.filter((stroke) => !wiped.has(stroke.id)),
    }));
    const selection = this.#store.ui.selection;
    if (selection.some((id) => doomed.has(id))) this.#store.setUi({ selection: selection.filter((id) => !doomed.has(id)) });
  }

  #hover(input: PointerInput): void {
    const tool = this.#store.ui.tool;
    this.#hoverId = tool === "select" ? (input.hit.id ?? input.hit.handle?.id ?? null) : null;
    if (tool === "laser") {
      this.#laserDot = this.#here();
      this.#lastLaserMove = Math.max(this.#lastLaserMove, this.#now() - LASER_HOLD_MS);
      this.#laserFade = 1;
      this.#kickLaser();
    }
    this.#snap = SNAPPING_TOOLS.has(tool) ? this.#snapPoint(this.#here(), input.alt).target : null;
  }
}

function boxOf(corner: Point, other: Point): DraftBox {
  return {
    x: Math.min(corner[0], other[0]),
    y: Math.min(corner[1], other[1]),
    w: Math.abs(other[0] - corner[0]),
    h: Math.abs(other[1] - corner[1]),
  };
}

const bearingOf = (ship: ShipElement, point: Point): number => bearing([ship.x, ship.y], point);

const signedDegrees = (degrees: number): number => ((((degrees % 360) + 540) % 360) - 180);

function turnHint(turned: number): string {
  if (turned === 0) return "Drag around the group to turn it. Hold Shift for 15° steps.";
  return `Group turned ${Math.abs(turned)}° ${turned < 0 ? "left" : "right"}. Hold Shift for 15° steps.`;
}
