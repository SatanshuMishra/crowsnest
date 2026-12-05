import { describe, expect, it } from "vitest";
import {
  anchorsOf,
  attachRoutesAtShips,
  centreOf,
  cloneElements,
  isInkStroke,
  isPlanElement,
  mirrored,
  pinRoutes,
  rotatedAbout,
  translated,
} from "./elements";
import type { ArrowElement, PlanElement, RouteElement, ShipElement, TextElement } from "./types";

function ship(id: string, x: number, y: number): ShipElement {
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
  };
}

function route(id: string, points: RouteElement["points"], shipId: string | null = null): RouteElement {
  return { id, kind: "route", points, color: "ally", width: 2, dash: "solid", head: "end", shipId };
}

const arrow: ArrowElement = {
  id: "a1",
  kind: "arrow",
  a: [1, 1],
  b: [5, 1],
  control: [3, 3],
  color: "ink",
  width: 2,
  dash: "solid",
  head: "end",
};

const note: TextElement = { id: "t1", kind: "text", at: [4, 2], text: "Hold A", color: "ink", size: "md" };

const routeOf = (list: PlanElement[], id: string): RouteElement => {
  const found = list.find((element) => element.id === id);
  if (found?.kind !== "route") throw new Error(`no route ${id}`);
  return found;
};

describe("translated", () => {
  it("moves every anchor of an element, the curve control included", () => {
    expect(translated(arrow, 1, -1)).toMatchObject({ a: [2, 0], b: [6, 0], control: [4, 2] });
    expect(translated(ship("s1", 3, 3), 1, 2)).toMatchObject({ x: 4, y: 5 });
    expect(translated(route("r1", [[0, 0], [2, 2]]), 1, 1)).toMatchObject({ points: [[1, 1], [3, 3]] });
  });

  it("leaves the original untouched", () => {
    const original = route("r1", [[0, 0], [2, 2]]);
    translated(original, 5, 5);
    expect(original.points).toEqual([[0, 0], [2, 2]]);
  });
});

describe("turning and mirroring", () => {
  it("turns every anchor and a ship heading around a centre", () => {
    const turned = rotatedAbout({ ...ship("s1", 4, 2), heading: 350 }, [2, 2], 90);
    expect(turned).toMatchObject({ x: expect.closeTo(2, 9), y: expect.closeTo(4, 9), heading: 80 });
    expect(rotatedAbout(arrow, [3, 1], 180)).toMatchObject({
      a: [expect.closeTo(5, 9), expect.closeTo(1, 9)],
      b: [expect.closeTo(1, 9), expect.closeTo(1, 9)],
      control: [expect.closeTo(3, 9), expect.closeTo(-1, 9)],
    });
  });

  it("mirrors positions across the middle of the map and turns ships to match", () => {
    expect(mirrored({ ...ship("s1", 6, 8), heading: 135 }, "topBottom", 40)).toMatchObject({ x: 6, y: 32, heading: 45 });
    expect(mirrored({ ...ship("s1", 6, 8), heading: 90 }, "leftRight", 40)).toMatchObject({ x: 34, y: 8, heading: 270 });
    expect(mirrored(note, "leftRight", 40)).toMatchObject({ at: [36, 2] });
  });
});

describe("anchors", () => {
  it("lists the points that place each element", () => {
    expect(anchorsOf(ship("s1", 3, 4))).toEqual([[3, 4]]);
    expect(anchorsOf(arrow)).toEqual([[1, 1], [5, 1]]);
    expect(anchorsOf(note)).toEqual([[4, 2]]);
  });

  it("centres a selection on the mean of its anchors", () => {
    expect(centreOf([ship("s1", 0, 0), note])).toEqual([2, 1]);
    expect(centreOf([])).toBeNull();
  });
});

describe("routes attached to ships", () => {
  it("moves the first point of an attached route onto its ship", () => {
    const list = pinRoutes([ship("s1", 10, 10), route("r1", [[8, 8], [12, 4], [15, 2]], "s1")]);
    expect(routeOf(list, "r1").points).toEqual([[10, 10], [12, 4], [15, 2]]);
  });

  it("leaves loose routes and routes whose ship is gone where they are", () => {
    const loose = route("r1", [[8, 8], [12, 4]]);
    const orphan = route("r2", [[1, 1], [2, 2]], "gone");
    const list = [ship("s1", 10, 10), loose, orphan];
    expect(pinRoutes(list)).toEqual(list);
  });

  it("attaches a loose route that starts within fifty metres of a ship", () => {
    const list = attachRoutesAtShips([
      ship("s1", 10, 10),
      route("near", [[10.03, 10], [14, 14]]),
      route("far", [[10.2, 10], [14, 14]]),
    ]);
    expect(routeOf(list, "near").shipId).toBe("s1");
    expect(routeOf(list, "far").shipId).toBeNull();
  });

  it("keeps an attached route on the copy of its ship when both are cloned", () => {
    const copies = cloneElements([ship("s1", 10, 10), route("r1", [[10, 10], [14, 14]], "s1")], 1, 2);
    const [shipCopy, routeCopy] = copies;
    expect(shipCopy?.id).not.toBe("s1");
    expect(routeCopy?.id).not.toBe("r1");
    expect(routeCopy).toMatchObject({ shipId: shipCopy?.id, points: [[11, 12], [15, 16]] });
    expect(shipCopy).toMatchObject({ x: 11, y: 12 });
  });

  it("detaches a cloned route whose ship was not cloned with it", () => {
    const [copy] = cloneElements([route("r1", [[10, 10], [14, 14]], "s1")]);
    expect(copy).toMatchObject({ kind: "route", shipId: null });
  });
});

describe("element guards", () => {
  it("accepts every well-formed element", () => {
    for (const element of [ship("s1", 1, 1), { ...ship("s2", 1, 1), torpIndex: 0 }, route("r1", [[0, 0], [1, 1]], "s1"), arrow, note]) {
      expect(isPlanElement(element)).toBe(true);
    }
  });

  it("rejects elements with a missing or mistyped field", () => {
    expect(isPlanElement({ ...ship("s1", 1, 1), cls: "frigate" })).toBe(false);
    expect(isPlanElement({ ...ship("s1", 1, 1), torpIndex: "1" })).toBe(false);
    expect(isPlanElement({ ...route("r1", [[0, 0]]), points: [] })).toBe(false);
    expect(isPlanElement({ ...arrow, control: [1] })).toBe(false);
    expect(isPlanElement({ ...note, kind: "sticker" })).toBe(false);
    expect(isPlanElement({ ...note, at: [1, Number.NaN] })).toBe(false);
    expect(isPlanElement(null)).toBe(false);
  });

  it("checks ink strokes", () => {
    expect(isInkStroke({ id: "i1", points: [[0, 0], [1, 1]], color: "laser", width: 3 })).toBe(true);
    expect(isInkStroke({ id: "i1", points: [[0, 0]], color: "amber", width: 3 })).toBe(false);
  });
});
