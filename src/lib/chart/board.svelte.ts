import { flushSync } from "svelte";
import { clamp } from "./geometry";
import { BoardHold, boardStage } from "./hold";
import {
  blendView,
  clampToSquare,
  easeInOut,
  easeOut,
  fitScale,
  fittedView,
  isShip,
  parseHandle,
  zoomedView,
  type ShipPose,
} from "./render";
import { chart } from "./store.svelte";
import { BoardTools, NO_HIT, type BoardHit } from "./tools.svelte";
import type { PlanElement, Point } from "./types";

export interface BoardView {
  x: number;
  y: number;
  k: number;
}

export interface ShipTween {
  from: ReadonlyMap<string, ShipPose>;
  eased: number;
}

export interface BoardContext {
  clientX: number;
  clientY: number;
  world: Point;
  id: string | null;
  pointerId: number | null;
}

export const VIEW_ANIMATION_MS = 220;

class BoardState {
  view = $state.raw<BoardView>({ x: 0, y: 0, k: 1 });
  width = $state(0);
  height = $state(0);
  pointer = $state.raw<Point | null>(null);
  hint = $state("");
  svg: SVGSVGElement | null = null;
  fitK = $state(1);
  tween = $state.raw<ShipTween | null>(null);
  fitted = false;
  viewRun = 0;
  tweenRun = 0;
}

export const board = new BoardState();

export const boardTools = new BoardTools(chart, {
  get view() {
    return board.view;
  },
  panBy,
});

export const boardHold = new BoardHold(boardStage(chart, board, boardTools, flushSync));

function origin(): Point {
  const rect = board.svg?.getBoundingClientRect();
  return rect ? [rect.left, rect.top] : [0, 0];
}

function reducedMotion(): boolean {
  return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}

const canAnimate = (): boolean => typeof requestAnimationFrame === "function";

const clock = (): number => (typeof performance === "undefined" ? Date.now() : performance.now());

export function worldFromClient(clientX: number, clientY: number): Point {
  const [left, top] = origin();
  const { x, y, k } = board.view;
  return [(clientX - left - x) / k, (clientY - top - y) / k];
}

export function clientFromWorld(point: Point): Point {
  const [left, top] = origin();
  const { x, y, k } = board.view;
  return [left + x + point[0] * k, top + y + point[1] * k];
}

function stopViewAnimation(): void {
  board.viewRun += 1;
  board.fitted = false;
}

function animateView(target: BoardView, duration = VIEW_ANIMATION_MS): void {
  stopViewAnimation();
  const run = board.viewRun;
  if (!canAnimate()) {
    board.view = target;
    return;
  }
  const from = board.view;
  const start = clock();
  const instant = reducedMotion();
  const step = (now: number): void => {
    if (board.viewRun !== run) return;
    const t = instant ? 1 : clamp((now - start) / duration, 0, 1);
    board.view = blendView(from, target, easeOut(t));
    if (t < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

export function fit(animate = true): void {
  const map = chart.currentMap;
  if (!map || !board.width || !board.height) return;
  board.fitK = fitScale(map, board.width, board.height);
  const target = fittedView(map, board.width, board.height);
  if (animate) animateView(target);
  else {
    stopViewAnimation();
    board.view = target;
  }
  board.fitted = true;
}

export function resizeBoard(width: number, height: number): void {
  const previous = { width: board.width, height: board.height };
  board.width = width;
  board.height = height;
  if (!width || !height) return;
  const map = chart.currentMap;
  if (map) board.fitK = fitScale(map, width, height);
  if (!previous.width || !previous.height || board.fitted) {
    fit(false);
    return;
  }
  stopViewAnimation();
  const { x, y, k } = board.view;
  board.view = { k, x: x + (width - previous.width) / 2, y: y + (height - previous.height) / 2 };
}

export function zoomAt(factor: number, clientX: number, clientY: number): void {
  const [left, top] = origin();
  stopViewAnimation();
  board.view = zoomedView(board.view, factor, clientX - left, clientY - top, board.fitK);
}

export function zoomCentre(factor: number): void {
  const [left, top] = origin();
  zoomAt(factor, left + board.width / 2, top + board.height / 2);
}

export function panBy(dx: number, dy: number): void {
  stopViewAnimation();
  const { x, y, k } = board.view;
  board.view = { k, x: x + dx, y: y + dy };
}

export function startTween(previous: PlanElement[], duration = 650): void {
  if (reducedMotion() || !canAnimate()) return;
  const from = new Map(previous.filter(isShip).map((ship): [string, ShipPose] => [ship.id, { x: ship.x, y: ship.y, heading: ship.heading }]));
  board.tweenRun += 1;
  const run = board.tweenRun;
  const start = clock();
  board.tween = { from, eased: 0 };
  const step = (now: number): void => {
    if (board.tweenRun !== run) return;
    const t = clamp((now - start) / duration, 0, 1);
    board.tween = t < 1 ? { from, eased: easeInOut(t) } : null;
    if (t < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

export function startRouteFrom(shipId: string): void {
  boardTools.startRouteFrom(shipId);
}


export function clearRulers(): void {
  boardTools.clearRulers();
}

export function finishPath(): void {
  boardTools.finishPath();
}

export function popPathPoint(): boolean {
  return boardTools.popPathPoint();
}

export function cancelGesture(): boolean {
  return boardTools.cancelGesture();
}

export function hitOf(target: EventTarget | null): BoardHit {
  if (!(target instanceof Element)) return NO_HIT;
  const handle = target.closest("[data-handle]")?.getAttribute("data-handle");
  const ref = handle ? parseHandle(handle) : null;
  if (ref) return { id: null, handle: ref };
  return { id: target.closest("[data-id]")?.getAttribute("data-id") ?? null, handle: null };
}

export function contextAt(clientX: number, clientY: number): BoardContext | null {
  const svg = board.svg;
  if (!svg || typeof document === "undefined") return null;
  const target = document.elementFromPoint(clientX, clientY);
  if (!target || !svg.contains(target)) return null;
  const hit = hitOf(target);
  const raw = worldFromClient(clientX, clientY);
  const size = chart.currentMap?.imageKm;
  return {
    clientX,
    clientY,
    world: size === undefined ? raw : clampToSquare(raw, size),
    id: hit.id ?? hit.handle?.id ?? null,
    pointerId: null,
  };
}
