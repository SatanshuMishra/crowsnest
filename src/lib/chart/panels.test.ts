import { describe, expect, it, vi } from "vitest";
import {
  drawingHeading,
  fleetMeta,
  headingFrom,
  inListOrder,
  isClock,
  layoutTier,
  libraryView,
  niceScale,
  pageSummary,
  panelsForTier,
  pickedRange,
  placeMenu,
  planDrop,
  plansOnMap,
  pointRect,
  polygonArea,
  radiusFrom,
  readout,
  routeStats,
  saveLabel,
  selectionSummary,
  shiftedBefore,
  shipHeading,
  toggledPick,
  topLevelView,
  zoomPercent,
} from "./panels";
import type {
  AreaElement,
  ArrowElement,
  ChartShip,
  CircleElement,
  Library,
  Page,
  Plan,
  RouteElement,
  ShipElement,
  TextElement,
} from "./types";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

function ship(id: string, patch: Partial<ShipElement> = {}): ShipElement {
  return {
    id,
    kind: "ship",
    side: "ally",
    cls: "dd",
    shipId: null,
    label: "",
    heading: 0,
    x: 0,
    y: 0,
    rings: [],
    build: "concealed",
    state: "active",
    ...patch,
  };
}

function route(points: RouteElement["points"], patch: Partial<RouteElement> = {}): RouteElement {
  return { id: "r1", kind: "route", points, color: "ink", width: 2.5, dash: "solid", head: "end", shipId: null, ...patch };
}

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

function plan(id: string, name: string, mapId: string, patch: Partial<Plan> = {}): Plan {
  return { id, name, mapId, modeId: "domination_3point", team: 0, pageIds: [`${id}-p`], updatedAt: 0, ...patch };
}

const MAP_NAMES: Record<string, string> = { "38_Canada": "Shatter", "52_Britain": "Crash Zone Alpha" };
const mapName = (mapId: string): string => MAP_NAMES[mapId] ?? "Unknown map";

function library(): Library {
  return {
    version: 1,
    groups: [
      { id: "g1", name: "Clan", collapsed: false, planIds: ["a", "b"] },
      { id: "g2", name: "Randoms", collapsed: true, planIds: ["c"] },
      { id: "g3", name: "Empty", collapsed: false, planIds: [] },
    ],
    plans: {
      a: plan("a", "Alpha push", "52_Britain"),
      b: plan("b", "Hold the line", "38_Canada"),
      c: plan("c", "Brawl", "38_Canada"),
    },
    pages: {},
  };
}

describe("board zoom readings", () => {
  it("picks the smallest round scale bar near 110 pixels", () => {
    expect(niceScale(10)).toEqual({ km: 10, px: 100 });
    expect(niceScale(100)).toEqual({ km: 1, px: 100 });
    expect(niceScale(1)).toEqual({ km: 20, px: 20 });
  });

  it("states zoom relative to the fitted view", () => {
    expect(zoomPercent(30, 20)).toBe(150);
    expect(zoomPercent(20, 20)).toBe(100);
  });
});

describe("layout tiers", () => {
  it("splits widths at 1024 and 1180 pixels", () => {
    expect(layoutTier(960)).toBe("compact");
    expect(layoutTier(1100)).toBe("narrow");
    expect(layoutTier(1280)).toBe("wide");
  });

  it("closes the panels a narrower window cannot hold", () => {
    expect(panelsForTier({ library: true, inspector: true }, "wide", "narrow")).toEqual({
      library: false,
      inspector: true,
    });
    expect(panelsForTier({ library: true, inspector: true }, "wide", "compact")).toEqual({
      library: false,
      inspector: false,
    });
  });

  it("reopens the panels a wider window holds and keeps open ones open", () => {
    expect(panelsForTier({ library: false, inspector: false }, "compact", "wide")).toEqual({
      library: true,
      inspector: true,
    });
    expect(panelsForTier({ library: true, inspector: false }, "compact", "narrow")).toEqual({
      library: true,
      inspector: true,
    });
  });
});

describe("field input", () => {
  it("accepts a battle clock in minutes and seconds only", () => {
    expect(isClock("18:30")).toBe(true);
    expect(isClock(" 9:05 ")).toBe(true);
    expect(isClock("18:60")).toBe(false);
    expect(isClock("1830")).toBe(false);
  });

  it("wraps a typed heading into whole degrees and keeps the old one for junk", () => {
    expect(headingFrom("365", 90)).toBe(5);
    expect(headingFrom("-15", 90)).toBe(345);
    expect(headingFrom("44.6", 90)).toBe(45);
    expect(headingFrom("north", 90)).toBe(90);
    expect(headingFrom("", 90)).toBe(90);
  });

  it("keeps a typed radius at 100 metres or more", () => {
    expect(radiusFrom("2.5", 1)).toBe(2.5);
    expect(radiusFrom("0", 1)).toBe(0.1);
    expect(radiusFrom("wide", 3)).toBe(3);
  });
});

describe("route timing", () => {
  const leg: RouteElement["points"] = [
    [0, 0],
    [3, 4],
  ];

  it("times a free route at the default 33 knots", () => {
    const stats = routeStats(route(leg), [], () => 40);
    expect(stats.km).toBeCloseTo(5);
    expect(stats.knots).toBe(33);
    expect(stats.seconds).toBeCloseTo(5000 / (33 * 2.675));
  });

  it("times a route at the speed of the ship it is timed for", () => {
    const stats = routeStats(route(leg, { shipId: "s1" }), [ship("s1")], () => 40);
    expect(stats.knots).toBe(40);
    expect(stats.ship?.id).toBe("s1");
  });

  it("prefers a speed set on the route itself", () => {
    expect(routeStats(route(leg, { shipId: "s1", knots: 20 }), [ship("s1")], () => 40).knots).toBe(20);
  });

  it("measures an area in square kilometres", () => {
    expect(
      polygonArea([
        [0, 0],
        [2, 0],
        [2, 3],
        [0, 3],
      ]),
    ).toBe(6);
  });
});

describe("inspector headings", () => {
  it("names a chosen ship with its tier, nation, class and side", () => {
    expect(shipHeading(ship("s1"), shimakaze)).toEqual({
      title: "Shimakaze",
      meta: "Tier X · Japan · Destroyer · Friendly",
    });
  });

  it("names a ship with no hull chosen by its side and class", () => {
    expect(shipHeading(ship("s1", { side: "enemy", cls: "ca" }), null)).toEqual({
      title: "Enemy cruiser",
      meta: "No ship chosen, so ranges use typical values for the class",
    });
  });

  const arrow = (patch: Partial<ArrowElement>): ArrowElement => ({
    id: "a1",
    kind: "arrow",
    a: [0, 0],
    b: [3, 4],
    control: null,
    color: "ink",
    width: 2.5,
    dash: "solid",
    head: "end",
    ...patch,
  });

  it("calls an arrow a line when it has no heads and curved when it bends", () => {
    expect(drawingHeading(arrow({}), [], () => 33)).toEqual({ title: "Arrow", meta: "5.00 km", icon: "arrow" });
    expect(drawingHeading(arrow({ head: "none" }), [], () => 33).title).toBe("Line");
    expect(drawingHeading(arrow({ head: "none" }), [], () => 33).icon).toBe("line");
    expect(drawingHeading(arrow({ control: [3, 0] }), [], () => 33).title).toBe("Curved arrow");
  });

  it("gives a route its length, travel time and speed", () => {
    const timed = route(
      [
        [0, 0],
        [3, 4],
      ],
      { shipId: "s1" },
    );
    expect(drawingHeading(timed, [ship("s1")], () => 40)).toEqual({
      title: "Route",
      meta: "5.00 km · 0:47 at 40 kn",
      icon: "speed",
    });
  });

  it("gives a circle its radius, an area its size and a note no measure", () => {
    const circle: CircleElement = {
      id: "c1",
      kind: "circle",
      c: [0, 0],
      r: 2.5,
      color: "ink",
      width: 2.5,
      dash: "solid",
      showRadius: true,
    };
    const area: AreaElement = {
      id: "z1",
      kind: "area",
      points: [
        [0, 0],
        [2, 0],
        [2, 2],
        [0, 2],
      ],
      color: "ink",
      dash: "solid",
    };
    const note: TextElement = { id: "t1", kind: "text", at: [0, 0], text: "Push", color: "ink", size: "md" };
    expect(drawingHeading(circle, [], () => 33).meta).toBe("Radius 2.50 km");
    expect(drawingHeading(area, [], () => 33).meta).toBe("4.0 km²");
    expect(drawingHeading(note, [], () => 33)).toEqual({ title: "Note", meta: "", icon: "text" });
  });

  it("counts a mixed selection by ships and drawings", () => {
    const note: TextElement = { id: "t1", kind: "text", at: [0, 0], text: "Push", color: "ink", size: "md" };
    expect(selectionSummary([ship("s1"), ship("s2"), note])).toBe("2 ships, 1 drawing");
    expect(selectionSummary([note])).toBe("1 drawing");
  });

  it("sums up a page by drawings and ink strokes, leaving ships out", () => {
    const note: TextElement = { id: "t1", kind: "text", at: [0, 0], text: "Push", color: "ink", size: "md" };
    const page: Page = {
      id: "p1",
      name: "Spawn",
      clock: "20:00",
      elements: [ship("s1"), note, { ...note, id: "t2" }],
      ink: [{ id: "i1", points: [], color: "laser", width: 3 }],
    };
    expect(pageSummary(page, 0, 3)).toBe("Page 1 of 3 · 2 drawings · 1 ink stroke");
  });

  it("marks a fleet row by its rings or as unspotted", () => {
    expect(fleetMeta(ship("s1", { rings: ["detect", "main"] }))).toBe("2 rings");
    expect(fleetMeta(ship("s1"))).toBe("");
    expect(fleetMeta(ship("s1", { rings: ["detect"], state: "unspotted" }))).toBe("Unspotted");
  });
});

describe("library view", () => {
  const ids = (view: ReturnType<typeof libraryView>) =>
    view.map((entry) => [entry.group.id, entry.open, entry.plans.map((item) => item.id)]);

  it("lists every group with its plans and keeps collapsed groups shut", () => {
    expect(ids(libraryView(library(), "", mapName))).toEqual([
      ["g1", true, ["a", "b"]],
      ["g2", false, ["c"]],
      ["g3", true, []],
    ]);
  });

  it("searches plan and map names, opening every group with a match and hiding the rest", () => {
    expect(ids(libraryView(library(), "shat", mapName))).toEqual([
      ["g1", true, ["b"]],
      ["g2", true, ["c"]],
    ]);
    expect(ids(libraryView(library(), "  ALPHA ", mapName))).toEqual([["g1", true, ["a"]]]);
    expect(libraryView(library(), "nothing here", mapName)).toEqual([]);
  });

  it("lists the plans no group holds by name, searches them like the rest and keeps them last", () => {
    const base = library();
    const loose: Library = {
      ...base,
      plans: {
        ...base.plans,
        z: plan("z", "Zigzag", "52_Britain"),
        d: plan("d", "Defend", "38_Canada"),
        e: plan("e", "Anchor", "38_Canada"),
      },
    };
    const named = (query: string) => topLevelView(loose, query, mapName).map((item) => item.id);
    expect(ids(libraryView(loose, "", mapName))).toEqual(ids(libraryView(base, "", mapName)));
    expect(named("")).toEqual(["e", "d", "z"]);
    expect(named("zig")).toEqual(["z"]);
    expect(named("shat")).toEqual(["e", "d"]);
    expect(topLevelView(base, "", mapName)).toEqual([]);
    expect(plansOnMap(loose, "38_Canada").map((item) => item.id)).toEqual(["b", "c", "e", "d"]);
  });

  it("works out what dropping a dragged plan does", () => {
    const base = library();
    const loose: Library = { ...base, plans: { ...base.plans, z: plan("z", "Zigzag", "52_Britain") } };
    const top = { groupId: null, beforeId: null };
    expect(planDrop(loose, "a", { groupId: "g2", beforeId: "c" })).toEqual({ groupId: "g2", beforeId: "c" });
    expect(planDrop(loose, "a", { groupId: "g3", beforeId: null })).toEqual({ groupId: "g3", beforeId: null });
    expect(planDrop(loose, "a", { groupId: "g1", beforeId: "a" })).toBeNull();
    expect(planDrop(loose, "a", { groupId: null, beforeId: "z" })).toEqual(top);
    expect(planDrop(loose, "z", top)).toBeNull();
    expect(planDrop(loose, "z", { groupId: "g2", beforeId: null })).toEqual({ groupId: "g2", beforeId: null });
  });

  it("finds the plans made for a map in library order", () => {
    expect(plansOnMap(library(), "38_Canada").map((item) => item.id)).toEqual(["b", "c"]);
  });

  it("works out where a plan lands when moved up or down its group", () => {
    expect(shiftedBefore(["a", "b", "c"], "b", -1)).toBe("a");
    expect(shiftedBefore(["a", "b", "c"], "b", 1)).toBeNull();
    expect(shiftedBefore(["a", "b", "c"], "a", 1)).toBe("c");
    expect(shiftedBefore(["a", "b", "c"], "a", -1)).toBeUndefined();
    expect(shiftedBefore(["a", "b", "c"], "c", 1)).toBeUndefined();
  });
});

describe("picking several plans", () => {
  it("starts a pick from the open plan, then adds and drops plans one at a time", () => {
    expect(toggledPick([], "b", "a")).toEqual(["a", "b"]);
    expect(toggledPick([], "b", null)).toEqual(["b"]);
    expect(toggledPick(["a", "b"], "c", "a")).toEqual(["a", "b", "c"]);
    expect(toggledPick(["a", "b"], "a", "a")).toEqual(["b"]);
  });

  it("picks every plan between the anchor and the clicked plan, in either direction", () => {
    const order = ["a", "b", "c", "d"];
    expect(pickedRange(order, "b", "d")).toEqual(["b", "c", "d"]);
    expect(pickedRange(order, "d", "b")).toEqual(["b", "c", "d"]);
    expect(pickedRange(order, null, "c")).toEqual(["c"]);
    expect(pickedRange(order, "z", "c")).toEqual(["c"]);
    expect(pickedRange(order, "a", "z")).toEqual([]);
  });

  it("exports picked plans in the order the list shows them", () => {
    expect(inListOrder(["a", "b", "c"], ["c", "x", "a"])).toEqual(["a", "c", "x"]);
  });
});

describe("menu placement", () => {
  const viewport = { width: 1000, height: 600 };
  const anchor = { left: 100, top: 200, right: 132, bottom: 232 };
  const size = { width: 200, height: 150 };

  it("opens below its button, or above when asked", () => {
    expect(placeMenu(anchor, size, viewport, "below")).toEqual({ left: 100, top: 238 });
    expect(placeMenu(anchor, size, viewport, "above")).toEqual({ left: 100, top: 44 });
  });

  it("flips to the side with room", () => {
    expect(placeMenu({ ...anchor, top: 500, bottom: 532 }, size, viewport, "below").top).toBe(344);
    expect(placeMenu({ ...anchor, top: 40, bottom: 72 }, size, viewport, "above").top).toBe(78);
  });

  it("opens a context menu at the pointer, turning back from the window edges", () => {
    expect(placeMenu(pointRect(300, 200), size, viewport, "below")).toEqual({ left: 300, top: 206 });
    expect(placeMenu(pointRect(900, 560), size, viewport, "below")).toEqual({ left: 792, top: 404 });
  });

  it("stays inside the window", () => {
    expect(placeMenu({ ...anchor, left: 950, right: 982 }, size, viewport, "below").left).toBe(792);
  });
});

describe("status text", () => {
  it("says whether the plans are saved", () => {
    expect(saveLabel("saving")).toEqual({ text: "Saving…", failed: false });
    expect(saveLabel("saved")).toEqual({ text: "Saved", failed: false });
    expect(saveLabel("idle")).toEqual({ text: "Saved", failed: false });
    expect(saveLabel("failed")).toEqual({ text: "Not saved", failed: true });
  });

  it("reads the grid square and the distance from the battle area corner", () => {
    const map = { imageKm: 30, km: 24 };
    expect(readout(map, [3.5, 26.9])).toEqual({ square: "J1", coords: "0.5, 23.9 km" });
    expect(readout(map, [1, 1]).square).toBeNull();
  });
});
