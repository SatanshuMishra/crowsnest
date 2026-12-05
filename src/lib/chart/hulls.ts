import type { ShipClass } from "./types";

export interface ClassInfo {
  id: ShipClass;
  name: string;
  short: string;
  key: string;
}

export interface Hull {
  outline: string;
  pieces: readonly string[];
}

export const CLASSES: readonly ClassInfo[] = [
  { id: "dd", name: "Destroyer", short: "DD", key: "1" },
  { id: "ca", name: "Cruiser", short: "CA", key: "2" },
  { id: "bb", name: "Battleship", short: "BB", key: "3" },
  { id: "cv", name: "Aircraft carrier", short: "CV", key: "4" },
  { id: "ss", name: "Submarine", short: "SS", key: "5" },
];

type Point = readonly [number, number];

const GAME_UNIT = 1.3;
const fixed = (value: number): number => Math.round(value * 1000) / 1000;

export const polygon = (points: readonly Point[]): string =>
  `M${points.map(([x, y]) => `${fixed((x - 4.5) * GAME_UNIT)} ${fixed((y - 8) * GAME_UNIT)}`).join("L")}Z`;

const TRIANGLE: readonly Point[] = [[9, 16], [4.5, 0], [0, 16]];
const PENTAGON: readonly Point[] = [[4.5, 0.5], [9, 5.624], [9, 16], [0, 16], [0, 5.624]];

const hullOf = (outline: readonly Point[], pieces: readonly (readonly Point[])[]): Hull => ({
  outline: polygon(outline),
  pieces: pieces.map(polygon),
});

export const HULLS: Record<ShipClass, Hull> = {
  dd: hullOf(TRIANGLE, [[[1.25, 15], [7.75, 15], [4.5, 3]]]),
  ca: hullOf(PENTAGON, [[[8, 6], [4.5, 2], [1, 6], [1, 7], [8, 10]], [[1, 15], [8, 15], [8, 12], [1, 9]]]),
  bb: hullOf(PENTAGON, [[[1, 6], [4.5, 2], [8, 6], [8, 9]], [[1, 7.456], [1, 8.544], [8, 11.544], [8, 10.456]], [[1, 15], [1, 10], [8, 13], [8, 15]]]),
  cv: hullOf(PENTAGON, [[[8, 6], [4.5, 2], [1, 6], [1, 7], [8, 7]], [[8, 8], [5, 8], [5, 15], [8, 15]], [[4, 8], [1, 8], [1, 15], [4, 15]]]),
  ss: hullOf(TRIANGLE, [[[7.208, 13], [7.75, 15], [1.25, 15], [1.792, 13]], [[6.9375, 12], [4.5, 3], [2.0625, 12]]]),
};
