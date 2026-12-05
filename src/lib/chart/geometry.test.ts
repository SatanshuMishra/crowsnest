import { describe, expect, it } from "vitest";
import {
  bearing,
  boundsOf,
  controlFromMidpoint,
  formatDuration,
  formatKm,
  gridSquare,
  midpointOf,
  pointInPolygon,
  pointToPolyline,
  pointToSegment,
  polylineLength,
  quadraticPoints,
  sampleSmooth,
  simplify,
  smoothPath,
  snapToAngle,
  travelSeconds,
} from "./geometry";
import type { Point } from "./types";

const map = { imageKm: 30, km: 24 };

describe("distances and times", () => {
  it("shows short distances in metres and longer ones in kilometres", () => {
    expect(formatKm(0.42)).toBe("420 m");
    expect(formatKm(3.456)).toBe("3.46 km");
    expect(formatKm(12.34)).toBe("12.3 km");
  });

  it("turns a distance and a speed into seconds of game time", () => {
    expect(travelSeconds(2.675, 1)).toBeCloseTo(1000);
    expect(travelSeconds(5, 0)).toBe(0);
  });

  it("formats seconds as minutes and padded seconds", () => {
    expect(formatDuration(65.4)).toBe("1:05");
    expect(formatDuration(600)).toBe("10:00");
  });

  it("measures bearings clockwise from north", () => {
    const origin: Point = [5, 5];
    expect(bearing(origin, [5, 1])).toBeCloseTo(0);
    expect(bearing(origin, [9, 5])).toBeCloseTo(90);
    expect(bearing(origin, [5, 9])).toBeCloseTo(180);
    expect(bearing(origin, [1, 5])).toBeCloseTo(270);
  });

  it("snaps a direction to the nearest step and keeps the length", () => {
    const [x, y] = snapToAngle([0, 0], [10, 1]);
    expect(x).toBeCloseTo(Math.hypot(10, 1));
    expect(y).toBeCloseTo(0);
  });
});

describe("gridSquare", () => {
  it("names squares inside the playable area from A1 to J10", () => {
    expect(gridSquare(map, [3.1, 3.1])).toBe("A1");
    expect(gridSquare(map, [26.9, 26.9])).toBe("J10");
    expect(gridSquare(map, [8.1, 3.1])).toBe("A3");
  });

  it("has no square outside the playable area", () => {
    expect(gridSquare(map, [1, 1])).toBeNull();
    expect(gridSquare(map, [28, 10])).toBeNull();
  });
});

describe("curves", () => {
  it("draws nothing for one point and a straight line for two", () => {
    expect(smoothPath([[1, 1]])).toBe("");
    expect(smoothPath([[0, 0], [10, 0]])).toBe("M0 0L10 0");
  });

  it("draws one cubic segment per gap between points", () => {
    const d = smoothPath([[0, 0], [5, 5], [10, 0]]);
    expect(d.startsWith("M0 0C")).toBe(true);
    expect(d.split("C")).toHaveLength(3);
    expect(d.endsWith(" 10 0")).toBe(true);
  });

  it("samples a smooth path through its first and last points", () => {
    const points: Point[] = [[0, 0], [5, 5], [10, 0]];
    const samples = sampleSmooth(points, 8);
    expect(samples).toHaveLength(17);
    expect(samples[0]).toEqual([0, 0]);
    expect(samples[8]).toEqual([5, 5]);
    expect(samples.at(-1)).toEqual([10, 0]);
  });

  it("keeps a curved arrow passing through the midpoint it was dragged to", () => {
    const a: Point = [0, 0];
    const b: Point = [10, 0];
    const control = controlFromMidpoint(a, b, [5, 4]);
    expect(midpointOf(a, b, control)).toEqual([5, 4]);
    const points = quadraticPoints(a, b, control, 2);
    expect(points).toEqual([a, [5, 4], b]);
  });

  it("treats an arrow without a control point as straight", () => {
    expect(quadraticPoints([0, 0], [4, 0], null)).toEqual([[0, 0], [4, 0]]);
    expect(midpointOf([0, 0], [4, 2], null)).toEqual([2, 1]);
  });
});

describe("hit testing", () => {
  const square: Point[] = [[0, 0], [4, 0], [4, 4], [0, 4]];

  it("measures a polyline along its segments", () => {
    expect(polylineLength([[0, 0], [3, 4], [3, 10]])).toBe(11);
    expect(polylineLength([[2, 2]])).toBe(0);
  });

  it("measures the distance to the nearest point of a segment", () => {
    expect(pointToSegment([2, 3], [0, 0], [4, 0])).toBe(3);
    expect(pointToSegment([7, 4], [0, 0], [4, 0])).toBe(5);
    expect(pointToSegment([3, 4], [0, 0], [0, 0])).toBe(5);
  });

  it("measures the distance to the nearest segment of a polyline", () => {
    expect(pointToPolyline([5, 1], [[0, 0], [4, 0], [4, 4]])).toBe(1);
  });

  it("tells points inside a polygon from points outside", () => {
    expect(pointInPolygon([2, 2], square)).toBe(true);
    expect(pointInPolygon([5, 2], square)).toBe(false);
  });

  it("drops points closer than the tolerance but keeps both ends", () => {
    const points: Point[] = [[0, 0], [0.1, 0], [1, 0], [1.05, 0], [1.1, 0]];
    expect(simplify(points, 0.5)).toEqual([[0, 0], [1, 0], [1.1, 0]]);
  });

  it("bounds a set of points", () => {
    expect(boundsOf([[1, 5], [4, 2], [3, 3]])).toEqual({ x: 1, y: 2, w: 3, h: 3 });
  });
});
