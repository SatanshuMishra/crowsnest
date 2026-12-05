import type { PlanElement, Point } from "./types";

export interface BoardView {
  x: number;
  y: number;
  k: number;
}

class BoardState {
  view = $state.raw<BoardView>({ x: 0, y: 0, k: 1 });
  width = $state(0);
  height = $state(0);
  pointer = $state.raw<Point | null>(null);
  hint = $state("");
  svg: SVGSVGElement | null = null;
}

export const board = new BoardState();

function origin(): Point {
  const rect = board.svg?.getBoundingClientRect();
  return rect ? [rect.left, rect.top] : [0, 0];
}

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

export function fit(animate = true): void {
  void animate;
}

export function zoomAt(factor: number, clientX: number, clientY: number): void {
  void factor;
  void clientX;
  void clientY;
}

export function zoomCentre(factor: number): void {
  void factor;
}

export function panBy(dx: number, dy: number): void {
  void dx;
  void dy;
}

export function startTween(previous: PlanElement[], duration = 650): void {
  void previous;
  void duration;
}

export function startRouteFrom(shipId: string): void {
  void shipId;
}

export function startRulerAt(point: Point, knots: number | null = null): void {
  void point;
  void knots;
}

export function clearRulers(): void {}

export function finishPath(): void {}

export function popPathPoint(): boolean {
  return false;
}

export function cancelGesture(): boolean {
  return false;
}
