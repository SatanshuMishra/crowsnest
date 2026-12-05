import { describe, expect, it } from "vitest";
import { indexCatalog } from "./catalog.svelte";
import {
  BOARD_INSETS,
  fitScale,
  labelSpotBelow,
  shipPx,
  shipSizeOf,
  fittedView,
  handleKey,
  handlesOf,
  onionGhosts,
  parseHandle,
  placeShipLabels,
  routeStats,
  rulerReadout,
  tweenedPoses,
  zoomedView,
  type HandleRef,
} from "./render";
import type { AreaElement, ChartShip, RouteElement, ShipElement, TextElement } from "./types";

const shimakaze: ChartShip = {
  id: "PJSD012",
  name: "Shimakaze",
  tier: 10,
  cls: "dd",
  nation: "Japan",
  conceal: 6.8,
  air: 2.9,
  speed: 40,
  main: 12,
  torp: [8, 12],
  radar: null,
  hydro: null,
  hydroTorp: null,
  airstrike: null,
  subLoc: null,
  hydrophone: null,
  ping: null,
};

const index = indexCatalog({ build: 1, maps: [], layouts: [], ships: [shimakaze] });

function shipAt(id: string, x: number, y: number, patch: Partial<ShipElement> = {}): ShipElement {
  return {
    id,
    kind: "ship",
    side: "ally",
    cls: "dd",
    shipId: null,
    label: "",
    heading: 0,
    x,
    y,
    rings: [],
    build: "concealed",
    state: "active",
    ...patch,
  };
}

const route = (patch: Partial<RouteElement>): RouteElement => ({
  id: "r1",
  kind: "route",
  points: [[0, 0], [0, 10.7]],
  color: "ally",
  width: 2,
  dash: "solid",
  head: "end",
  shipId: null,
  ...patch,
});

const note = (at: [number, number], text: string): TextElement => ({ id: `t${at.join("-")}`, kind: "text", at, text, color: "ink", size: "md" });

const named = (ship: ShipElement): string => ship.label;

describe("routeStats", () => {
  it("times a route tied to a ship at that ship's speed", () => {
    const stats = routeStats(route({ shipId: "s1" }), [shipAt("s1", 0, 0, { shipId: "PJSD012" })], index);
    expect(stats.ship?.id).toBe("s1");
    expect(stats.knots).toBe(40);
    expect(stats.km).toBeCloseTo(10.7, 6);
    expect(stats.seconds).toBeCloseTo(100, 6);
  });

  it("prefers the route's own speed and falls back to 33 knots when no ship is tied", () => {
    expect(routeStats(route({ shipId: "s1", knots: 20 }), [shipAt("s1", 0, 0, { shipId: "PJSD012" })], index).knots).toBe(20);
    expect(routeStats(route({}), [], index)).toMatchObject({ knots: 33, ship: null });
  });
});

describe("rulerReadout", () => {
  it("reads the distance, the compass bearing and the travel time", () => {
    expect(rulerReadout({ a: [0, 0], b: [3, 4], knots: null })).toEqual({
      distance: "5.00 km",
      detail: "143° · 0:57 at 33 kn",
      mid: [1.5, 2],
    });
    expect(rulerReadout({ a: [0, 0], b: [3, 4], knots: 40 }).detail).toBe("143° · 0:47 at 40 kn");
  });
});

const BELOW = labelSpotBelow(12);

describe("ship size", () => {
  it("draws the default ship one step larger than before and keeps sizes on the scale", () => {
    expect(shipPx(shipSizeOf({}))).toBe(24);
    expect(shipPx(4)).toBe(20);
    expect(shipSizeOf({ size: 0 })).toBe(1);
    expect(shipSizeOf({ size: 14 })).toBe(10);
  });
});

describe("placeShipLabels", () => {
  it("puts a label under its ship when there is room and skips ships without a caption", () => {
    const spots = placeShipLabels({ ships: [shipAt("s1", 10, 10, { label: "Lead" }), shipAt("s2", 30, 30)], k: 10, captionOf: named });
    expect(spots.get("s1")).toEqual(BELOW);
    expect(spots.has("s2")).toBe(false);
  });

  it("lifts a label above its ship when another ship sits just below", () => {
    const ships = [shipAt("s1", 10, 10, { label: "Lead" }), shipAt("s2", 10, 12, { label: "Wing" })];
    const spots = placeShipLabels({ ships, k: 10, captionOf: named });
    expect(spots.get("s1")).toMatchObject({ x: 0, y: -18 });
    expect(spots.get("s2")).toEqual(BELOW);
  });

  it("keeps a larger ship's label clear of its hull", () => {
    const spots = placeShipLabels({ ships: [shipAt("s1", 10, 10, { label: "Lead", size: 10 })], k: 10, captionOf: named });
    expect(spots.get("s1")).toEqual(labelSpotBelow(22));
  });

  it("keeps clear of text notes", () => {
    const spots = placeShipLabels({
      ships: [shipAt("s1", 10, 10, { label: "Shimakaze" })],
      k: 10,
      captionOf: named,
      obstacles: [note([9, 11.8], "Push")],
    });
    expect(spots.get("s1")).toMatchObject({ x: 0, y: -18 });
  });

  it("drops a label with nowhere to go unless its ship is selected", () => {
    const wall = "x".repeat(40);
    const obstacles = [note([15, 31.8], wall), note([15, 28.1], wall), note([15, 30], wall)];
    const ships = [shipAt("s1", 30, 30, { label: "Shimakaze" })];
    expect(placeShipLabels({ ships, k: 10, captionOf: named, obstacles }).get("s1")).toBeNull();
    expect(placeShipLabels({ ships, k: 10, captionOf: named, obstacles, selected: new Set(["s1"]) }).get("s1")).toEqual(BELOW);
  });
});

describe("handles", () => {
  it("offers a handle on every corner and an insert handle in every gap, closing the gap of an area", () => {
    const points: [number, number][] = [[0, 0], [2, 0], [2, 2]];
    const routeHandles = handlesOf(route({ points })).map(({ type, index: at, at: spot }) => [type, at, spot]);
    expect(routeHandles).toEqual([
      ["insert", 1, [1, 0]],
      ["insert", 2, [2, 1]],
      ["point", 0, [0, 0]],
      ["point", 1, [2, 0]],
      ["point", 2, [2, 2]],
    ]);
    const area: AreaElement = { id: "z1", kind: "area", points, color: "amber", dash: "dashed" };
    expect(handlesOf(area).filter((handle) => handle.type === "insert").at(-1)).toMatchObject({ index: 3, at: [1, 1] });
  });

  it("reads back the handle keys it writes and rejects anything else", () => {
    const ref: HandleRef = { id: "s1", type: "rotate", index: 0 };
    expect(parseHandle(handleKey(ref))).toEqual(ref);
    expect(parseHandle("s1:spin:0")).toBeNull();
    expect(parseHandle("s1:point:x")).toBeNull();
    expect(parseHandle("s1")).toBeNull();
  });
});

describe("view", () => {
  it("zooms about the pointer and stops at the zoom limits", () => {
    const view = { x: 0, y: 0, k: 10 };
    const zoomed = zoomedView(view, 2, 100, 50, 10);
    expect(zoomed.k).toBe(20);
    expect([(100 - zoomed.x) / zoomed.k, (50 - zoomed.y) / zoomed.k]).toEqual([10, 5]);
    expect(zoomedView(view, 100, 100, 50, 10).k).toBe(160);
    expect(zoomedView(view, 0.01, 100, 50, 10).k).toBe(5);
  });

  it("fits the playable square inside the board margins with the map centred", () => {
    const view = fittedView({ km: 30, imageKm: 40 }, 800, 600);
    expect(30 * view.k).toBeCloseTo(600 - 14 - 44, 9);
    expect(20 * view.k + view.x).toBeCloseTo(58 + (800 - 58 - 14) / 2, 9);
    expect(20 * view.k + view.y).toBeCloseTo(14 + (600 - 14 - 44) / 2, 9);
  });
});

describe("onionGhosts", () => {
  const previous = [shipAt("s1", 10, 10), shipAt("s2", 20, 20), shipAt("s3", 30, 30, { side: "enemy" }), shipAt("s4", 5, 5)];
  const current = [shipAt("s1", 12, 10), shipAt("s2", 20.01, 20), shipAt("s3", 31, 30, { side: "enemy" })];

  it("leaves a ghost for ships that moved or left since the previous page", () => {
    const ghosts = onionGhosts(previous, current, true).map((ghost) => [ghost.ship.id, ghost.to]);
    expect(ghosts).toEqual([
      ["s1", [12, 10]],
      ["s3", [31, 30]],
      ["s4", null],
    ]);
  });

  it("hides enemy ghosts with the enemy layer", () => {
    expect(onionGhosts(previous, current, false).map((ghost) => ghost.ship.id)).toEqual(["s1", "s4"]);
  });
});

describe("tweenedPoses", () => {
  it("glides ships between pages and turns them the short way round", () => {
    const poses = tweenedPoses(
      [shipAt("s1", 10, 4, { heading: 10 }), shipAt("s2", 0, 0)],
      new Map([["s1", { x: 0, y: 0, heading: 350 }]]),
      0.5,
    );
    const pose = poses.get("s1");
    expect([pose?.x, pose?.y]).toEqual([5, 2]);
    expect((pose?.heading ?? 0) % 360).toBeCloseTo(0, 9);
    expect(poses.has("s2")).toBe(false);
  });
});

describe("fitScale", () => {
  it("fits the playable area inside the board insets on the tighter axis", () => {
    const width = 1000 + BOARD_INSETS.left + BOARD_INSETS.right;
    const height = 600 + BOARD_INSETS.top + BOARD_INSETS.bottom;
    expect(fitScale({ km: 30 }, width, height)).toBe(20);
  });

  it("never fits below one pixel per kilometre, nor on a map with no playable area", () => {
    expect(fitScale({ km: 30 }, 40, 40)).toBe(1);
    expect(fitScale({ km: 0 }, 1000, 800)).toBe(1);
  });
});
