import { beforeEach, describe, expect, it, vi } from "vitest";
import { ChartCatalogStore } from "./catalog.svelte";
import type { HandleRef } from "./render";
import { ChartStore, type ChartTool } from "./store.svelte";
import { BoardTools, NO_HIT, type BoardViewport, type PointerInput } from "./tools.svelte";
import type {
  AreaElement,
  ArrowElement,
  ChartCatalog,
  ChartShip,
  CircleElement,
  InkStroke,
  Library,
  PlanElement,
  Point,
  RouteElement,
  ShipElement,
  TextElement,
} from "./types";

const backend = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: backend.invoke }));

const ZOOM = 10;

function hull(id: string, name: string, patch: Partial<ChartShip>): ChartShip {
  return {
    id,
    name,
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
    ...patch,
  };
}

const catalogData: ChartCatalog = {
  build: 1,
  state: "ready",
  maps: [{ id: "40_Test", name: "Test Bay", imageKm: 40, km: 40 }],
  layouts: [
    {
      mapId: "40_Test",
      modeId: "cvc_domination",
      caps: [
        { letter: "A", x: 10, y: 18, r: 3, base: false, team: 0 },
        { letter: "B", x: 10, y: 22, r: 3, base: false, team: 0 },
        { letter: "C", x: 20, y: 20, r: 3, base: false, team: -1 },
      ],
    },
  ],
  ships: [hull("PJSD012", "Shimakaze", {})],
};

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

const attachedRoute: RouteElement = {
  id: "r1",
  kind: "route",
  points: [[10, 10], [15, 15]],
  color: "ally",
  width: 2,
  dash: "solid",
  head: "end",
  shipId: "s1",
};

const looseRoute: RouteElement = { ...attachedRoute, id: "r2", points: [[30, 5], [34, 5], [38, 5]], shipId: null };

const arrow: ArrowElement = {
  id: "a1",
  kind: "arrow",
  a: [2, 2],
  b: [6, 2],
  control: null,
  color: "ally",
  width: 2,
  dash: "solid",
  head: "end",
};

const note: TextElement = { id: "t1", kind: "text", at: [12, 8], text: "Smoke here", color: "ink", size: "md" };
const stroke: InkStroke = { id: "i1", points: [[1, 1], [2, 2]], color: "laser", width: 3 };

function savedLibrary(): Library {
  return {
    version: 1,
    groups: [{ id: "g1", name: "Clan", collapsed: false, planIds: ["plan-a"] }],
    plans: {
      "plan-a": {
        id: "plan-a",
        name: "Opening",
        mapId: "40_Test",
        modeId: "cvc_domination",
        team: 0,
        pageIds: ["p1"],
        updatedAt: 1,
      },
    },
    pages: {
      p1: {
        id: "p1",
        name: "Spawn",
        clock: "20:00",
        elements: [
          shipAt("s1", 10, 10, { shipId: "PJSD012" }),
          shipAt("s2", 30, 30, { side: "enemy", cls: "bb" }),
          attachedRoute,
          looseRoute,
          arrow,
          note,
        ],
        ink: [stroke],
      },
    },
  };
}

async function bench() {
  backend.invoke.mockImplementation(async (command: string) => {
    if (command === "chart_catalog") return catalogData;
    if (command === "chart_library") return savedLibrary();
    return undefined;
  });
  const catalog = new ChartCatalogStore();
  await catalog.load();
  const store = new ChartStore({ catalog, storage: null });
  await store.load();
  const panBy = vi.fn<BoardViewport["panBy"]>();
  const tools = new BoardTools(store, { view: { x: 0, y: 0, k: ZOOM }, panBy }, () => 0);
  const use = (tool: ChartTool): void => {
    store.setUi({ tool });
    tools.toolChanged(tool);
  };
  return { store, tools, panBy, use };
}

const at = (x: number, y: number, patch: Partial<PointerInput> = {}): PointerInput => ({
  client: [x * ZOOM, y * ZOOM],
  world: [x, y],
  button: 0,
  shift: false,
  alt: false,
  mod: false,
  hit: NO_HIT,
  ...patch,
});

const onElement = (id: string): Partial<PointerInput> => ({ hit: { id, handle: null } });
const onHandle = (handle: HandleRef): Partial<PointerInput> => ({ hit: { id: handle.id, handle } });

function click(tools: BoardTools, input: PointerInput): void {
  tools.press(input);
  tools.release(input);
}

function drag(tools: BoardTools, from: PointerInput, ...path: PointerInput[]): void {
  tools.press(from);
  path.forEach((input) => tools.move(input));
  tools.release(path.at(-1) ?? from);
}

function added<K extends PlanElement["kind"]>(store: ChartStore, kind: K): Extract<PlanElement, { kind: K }>[] {
  const known = new Set(savedLibrary().pages.p1?.elements.map((element) => element.id));
  return store.elements.filter(
    (element): element is Extract<PlanElement, { kind: K }> => element.kind === kind && !known.has(element.id),
  );
}

const shipOf = (store: ChartStore, id: string): ShipElement | undefined =>
  store.elements.find((element): element is ShipElement => element.kind === "ship" && element.id === id);

const routeOf = (store: ChartStore, id: string): RouteElement | undefined =>
  store.elements.find((element): element is RouteElement => element.kind === "route" && element.id === id);

beforeEach(() => {
  backend.invoke.mockReset();
});

describe("select tool", () => {
  it("drags a ship by the pointer travel and undoes the whole drag in one step", async () => {
    const { store, tools } = await bench();
    drag(tools, at(10, 10, onElement("s1")), at(11, 10.5, onElement("s1")), at(12, 11, onElement("s1")));
    expect(shipOf(store, "s1")).toMatchObject({ x: 12, y: 11 });
    expect(store.ui.selection).toEqual(["s1"]);
    store.undo();
    expect(shipOf(store, "s1")).toMatchObject({ x: 10, y: 10 });
    expect(store.canUndo).toBe(false);
  });

  it("selects without nudging when the pointer barely moves", async () => {
    const { store, tools } = await bench();
    drag(tools, at(10, 10, onElement("s1")), at(10.2, 10.1, onElement("s1")));
    expect(shipOf(store, "s1")).toMatchObject({ x: 10, y: 10 });
    expect(store.ui.selection).toEqual(["s1"]);
    expect(store.canUndo).toBe(false);
  });

  it("drags a copy and leaves the original when Alt is held", async () => {
    const { store, tools } = await bench();
    drag(tools, at(10, 10, { ...onElement("s1"), alt: true }), at(13, 10, onElement("s1")));
    const [copy] = added(store, "ship");
    expect(shipOf(store, "s1")).toMatchObject({ x: 10, y: 10 });
    expect(copy).toMatchObject({ x: 13, y: 10, shipId: "PJSD012" });
    expect(store.ui.selection).toEqual([copy?.id]);
  });

  it("locks the drag to the longer axis while Shift is held", async () => {
    const { store, tools } = await bench();
    drag(tools, at(10, 10, onElement("s1")), at(14, 11, { ...onElement("s1"), shift: true }));
    expect(shipOf(store, "s1")).toMatchObject({ x: 14, y: 10 });
  });

  it("box-selects what lies wholly inside the marquee and skips hidden enemies", async () => {
    const { store, tools } = await bench();
    store.setUi({ layers: { ...store.ui.layers, enemies: false } });
    drag(tools, at(8, 7), at(32, 32));
    expect(new Set(store.ui.selection)).toEqual(new Set(["s1", "r1", "t1"]));
  });

  it("box-selects a ship that sits outside the map square from a marquee that starts off the map", async () => {
    const { store, tools } = await bench();
    store.addElements([shipAt("out", -3, 20)]);
    drag(tools, at(-6, 17), at(5, 24));
    expect(store.ui.selection).toEqual(["out"]);
  });

  it("draws the marquee box beyond the map square", async () => {
    const { tools } = await bench();
    tools.press(at(-6, 17));
    tools.move(at(45, 50));
    expect(tools.draft.marquee).toEqual({ x: -6, y: 17, w: 51, h: 33 });
  });

  it("keeps the marquee inside the map selecting as before", async () => {
    const { store, tools } = await bench();
    store.addElements([shipAt("out", -3, 20)]);
    drag(tools, at(8, 7), at(32, 32));
    expect(new Set(store.ui.selection)).not.toContain("out");
    expect(new Set(store.ui.selection)).toContain("s1");
  });

  it("clears the selection on a click in open water unless Shift is held", async () => {
    const { store, tools } = await bench();
    store.setUi({ selection: ["s1"] });
    click(tools, at(25, 35, { shift: true }));
    expect(store.ui.selection).toEqual(["s1"]);
    click(tools, at(25, 35));
    expect(store.ui.selection).toEqual([]);
  });

  it("hands a double-clicked ship back for the ship picker and opens a double-clicked note for editing", async () => {
    const { tools } = await bench();
    expect(tools.doubleClick(at(10, 10, onElement("s1")))?.id).toBe("s1");
    expect(tools.doubleClick(at(12, 8, onElement("t1")))).toBeNull();
    expect(tools.editing).toEqual({ id: "t1", isNew: false });
  });
});

describe("handles", () => {
  const rotate: HandleRef = { id: "s1", type: "rotate", index: 0 };
  const bearing52: Point = [10 + 3 * Math.sin((52 * Math.PI) / 180), 10 - 3 * Math.cos((52 * Math.PI) / 180)];

  it("turns a ship in 5 degree steps, or 15 with Shift", async () => {
    const { store, tools } = await bench();
    drag(tools, at(10, 7, onHandle(rotate)), at(...bearing52, onHandle(rotate)));
    expect(shipOf(store, "s1")?.heading).toBe(50);
    drag(tools, at(10, 7, onHandle(rotate)), at(...bearing52, { ...onHandle(rotate), shift: true }));
    expect(shipOf(store, "s1")?.heading).toBe(45);
  });

  it("turns a selected group around its centre in 5 degree steps, as one undo step", async () => {
    const { store, tools } = await bench();
    store.addElements([shipAt("s9", 14, 10, { heading: 90 })], { select: false });
    store.setUi({ selection: ["s1", "s9"] });
    const turn: HandleRef = { id: "s1", type: "turn", index: 0 };
    drag(tools, at(12, 6, onHandle(turn)), at(16, 10.1, onHandle(turn)));
    expect([shipOf(store, "s1")?.x, shipOf(store, "s1")?.y]).toEqual([expect.closeTo(12, 6), expect.closeTo(8, 6)]);
    expect([shipOf(store, "s9")?.x, shipOf(store, "s9")?.y]).toEqual([expect.closeTo(12, 6), expect.closeTo(12, 6)]);
    expect(shipOf(store, "s9")?.heading).toBe(180);
    store.undo();
    expect(shipOf(store, "s1")).toMatchObject({ x: 10, y: 10 });
  });

  it("detaches a route from its ship when its first point is dragged away", async () => {
    const { store, tools } = await bench();
    const start: HandleRef = { id: "r1", type: "point", index: 0 };
    drag(tools, at(10, 10, onHandle(start)), at(8, 12, onHandle(start)));
    expect(routeOf(store, "r1")).toMatchObject({ shipId: null, points: [[8, 12], [15, 15]] });
    expect(shipOf(store, "s1")).toMatchObject({ x: 10, y: 10 });
  });

  it("adds a turn where an insert handle is dragged to", async () => {
    const { store, tools } = await bench();
    const insert: HandleRef = { id: "r1", type: "insert", index: 1 };
    drag(tools, at(12.5, 12.5, onHandle(insert)), at(14, 11, onHandle(insert)));
    expect(routeOf(store, "r1")).toMatchObject({ shipId: "s1", points: [[10, 10], [14, 11], [15, 15]] });
  });

  it("removes a double-clicked route point but keeps at least two", async () => {
    const { store, tools } = await bench();
    const middle: HandleRef = { id: "r2", type: "point", index: 1 };
    tools.doubleClick(at(34, 5, onHandle(middle)));
    expect(routeOf(store, "r2")?.points).toEqual([[30, 5], [38, 5]]);
    tools.doubleClick(at(38, 5, onHandle(middle)));
    expect(routeOf(store, "r2")?.points).toEqual([[30, 5], [38, 5]]);
  });
});

describe("arrow, line, curve and circle tools", () => {
  it("draws an arrow in the current style, and the line tool drops the head", async () => {
    const { store, tools, use } = await bench();
    use("arrow");
    drag(tools, at(22, 26), at(27, 26));
    use("line");
    drag(tools, at(22, 34), at(27, 34));
    expect(added(store, "arrow")).toMatchObject([
      { a: [22, 26], b: [27, 26], control: null, color: "ink", width: 2.5, dash: "solid", head: "end" },
      { a: [22, 34], b: [27, 34], head: "none" },
    ]);
  });

  it("draws an arrow between two separate clicks", async () => {
    const { store, tools, use } = await bench();
    use("arrow");
    click(tools, at(22, 26));
    expect(added(store, "arrow")).toEqual([]);
    click(tools, at(27, 26));
    expect(added(store, "arrow")).toMatchObject([{ a: [22, 26], b: [27, 26] }]);
  });

  it("snaps an arrow end to a ship unless Alt is held, and to 15 degree steps with Shift", async () => {
    const { store, tools, use } = await bench();
    use("arrow");
    drag(tools, at(22, 26), at(10.5, 10.4));
    drag(tools, at(22, 26), at(10.5, 10.4, { alt: true }));
    drag(tools, at(22, 34), at(27, 34.6, { shift: true }));
    const [toShip, free, level] = added(store, "arrow");
    expect(toShip?.b).toEqual([10, 10]);
    expect(free?.b).toEqual([10.5, 10.4]);
    expect(level?.b[1]).toBeCloseTo(34, 9);
  });

  it("bends a curve through the click that follows the drag", async () => {
    const { store, tools, use } = await bench();
    use("curve");
    drag(tools, at(22, 26), at(28, 26));
    click(tools, at(25, 23));
    drag(tools, at(22, 34), at(28, 34));
    click(tools, at(25, 34));
    const [bent, straight] = added(store, "arrow");
    expect(bent).toMatchObject({ a: [22, 26], b: [28, 26], control: [25, 20] });
    expect(straight).toMatchObject({ a: [22, 34], b: [28, 34], control: null });
  });

  it("draws a circle from its centre out to the pointer and shows its radius", async () => {
    const { store, tools, use } = await bench();
    use("circle");
    drag(tools, at(22, 26), at(25, 30));
    const [circle] = added(store, "circle");
    expect(circle).toMatchObject<Partial<CircleElement>>({ c: [22, 26], r: 5, width: 2, showRadius: true });
  });
});

describe("route and area tools", () => {
  it("ties a route started on a ship to that ship and colours it for that side", async () => {
    const { store, tools, use } = await bench();
    use("route");
    click(tools, at(10.3, 10.2));
    click(tools, at(14, 26));
    click(tools, at(18, 28));
    expect(tools.finishPath()).toBe(true);
    expect(added(store, "route")).toMatchObject([
      { points: [[10, 10], [14, 26], [18, 28]], shipId: "s1", color: "ally", head: "end" },
    ]);
  });

  it("finishes a route on a double click and starts one from a ship on request", async () => {
    const { store, tools, use } = await bench();
    use("route");
    click(tools, at(22, 26));
    click(tools, at(26, 28));
    tools.doubleClick(at(26, 28));
    tools.startRouteFrom("s2");
    click(tools, at(26, 36));
    tools.finishPath();
    expect(added(store, "route")).toMatchObject([
      { points: [[22, 26], [26, 28]], shipId: null, color: "ink" },
      { points: [[30, 30], [26, 36]], shipId: "s2", color: "enemy" },
    ]);
  });

  it("takes back the last point, and keeps no route of a single point", async () => {
    const { store, tools, use } = await bench();
    use("route");
    click(tools, at(22, 26));
    click(tools, at(26, 28));
    expect(tools.popPathPoint()).toBe(true);
    tools.finishPath();
    expect(added(store, "route")).toEqual([]);
  });

  it("drops an unfinished route when another tool is picked", async () => {
    const { tools, use } = await bench();
    use("route");
    click(tools, at(22, 26));
    click(tools, at(26, 28));
    use("arrow");
    use("route");
    expect(tools.finishPath()).toBe(false);
  });

  it("closes an area on its first corner and draws it amber when the colour is ink", async () => {
    const { store, tools, use } = await bench();
    use("area");
    click(tools, at(22, 24));
    click(tools, at(28, 24));
    click(tools, at(28, 28));
    click(tools, at(22.3, 24.2));
    const areas = added(store, "area");
    expect(areas).toMatchObject<Partial<AreaElement>[]>([
      { points: [[22, 24], [28, 24], [28, 28]], color: "amber", dash: "dashed" },
    ]);
  });

  it("keeps no area of fewer than three corners", async () => {
    const { store, tools, use } = await bench();
    use("area");
    click(tools, at(22, 24));
    click(tools, at(28, 24));
    tools.finishPath();
    expect(added(store, "area")).toEqual([]);
  });
});

describe("ruler", () => {
  it("measures from a ship at that ship's speed and keeps only the latest ruler unless asked", async () => {
    const { store, tools, use } = await bench();
    use("ruler");
    drag(tools, at(10.2, 10.1), at(20, 30));
    expect(tools.rulers).toEqual([{ a: [10, 10], b: [20, 30], knots: 40 }]);
    drag(tools, at(22, 26), at(27, 26));
    expect(tools.rulers).toEqual([{ a: [22, 26], b: [27, 26], knots: null }]);
    store.setUi({ keepRulers: true });
    drag(tools, at(22, 34), at(27, 34));
    expect(tools.rulers).toHaveLength(2);
    tools.keepLastRuler();
    expect(tools.rulers).toEqual([{ a: [22, 34], b: [27, 34], knots: null }]);
    expect(store.elements).toHaveLength(savedLibrary().pages.p1?.elements.length ?? 0);
  });
});

describe("placing", () => {
  it("faces a placed ship right at the default size and leaves a destroyer without its detection ring", async () => {
    const { store, tools, use } = await bench();
    use("ship");
    click(tools, at(35, 20));
    expect(added(store, "ship")).toMatchObject([{ side: "ally", cls: "dd", x: 35, y: 20, heading: 90, rings: [], size: 5 }]);
    expect(store.ui.tool).toBe("ship");
  });

  it("places a ship at the size chosen for new ships", async () => {
    const { store, tools, use } = await bench();
    use("ship");
    store.setUi({ draft: { ...store.ui.draft, size: 8 } });
    click(tools, at(20, 20));
    expect(added(store, "ship")).toMatchObject([{ size: 8 }]);
  });

  it("selects a one-shot ship and returns to the select tool", async () => {
    const { store, tools, use } = await bench();
    use("ship");
    store.setUi({ draft: { side: "enemy", cls: "bb", shipId: null, oneShot: true, size: 5 } });
    click(tools, at(35, 20));
    const [ship] = added(store, "ship");
    expect(ship).toMatchObject({ side: "enemy", cls: "bb", heading: 90, rings: [] });
    expect(store.ui.selection).toEqual([ship?.id]);
    expect(store.ui.tool).toBe("select");
    expect(store.ui.draft.oneShot).toBe(false);
  });

  it("drops a marker with the chosen icon", async () => {
    const { store, tools, use } = await bench();
    use("marker");
    click(tools, at(22, 26));
    expect(added(store, "marker")).toMatchObject([{ at: [22, 26], icon: "smoke", color: "ink" }]);
  });

  it("opens a new note for writing, keeps it trimmed and drops it when left empty", async () => {
    const { store, tools, use } = await bench();
    use("text");
    click(tools, at(22, 26));
    const [draft] = added(store, "text");
    expect(tools.editing).toEqual({ id: draft?.id, isNew: true });
    tools.finishText("  Push left  ", true);
    expect(added(store, "text")).toMatchObject([{ at: [22, 26], text: "Push left" }]);
    expect(store.ui.tool).toBe("select");
    use("text");
    click(tools, at(22, 30));
    tools.finishText("   ", true);
    expect(added(store, "text")).toHaveLength(1);
    expect(tools.editing).toBeNull();
  });
});

describe("ink and eraser", () => {
  it("adds an ink stroke to the page and shows the ink layer again", async () => {
    const { store, tools, use } = await bench();
    store.setUi({ layers: { ...store.ui.layers, ink: false } });
    use("ink");
    drag(tools, at(22, 26), at(23, 27), at(24, 26), at(26, 26));
    const strokes = store.page?.ink ?? [];
    expect(strokes).toHaveLength(2);
    expect(strokes[1]).toMatchObject({ color: "laser", width: 3 });
    expect(strokes[1]?.points[0]).toEqual([22, 26]);
    expect(strokes[1]?.points.at(-1)).toEqual([26, 26]);
    expect(store.ui.layers.ink).toBe(true);
  });

  it("wipes the plan marks and ink it passes over, never ships, as one undo step", async () => {
    const { store, tools, use } = await bench();
    store.setUi({ selection: ["a1", "s2"] });
    use("eraser");
    drag(tools, at(4, 2), at(1.5, 1.5), at(30, 30));
    const ids = store.elements.map((element) => element.id);
    expect(ids).not.toContain("a1");
    expect(ids).toContain("s2");
    expect(store.page?.ink).toEqual([]);
    expect(store.ui.selection).toEqual(["s2"]);
    store.undo();
    expect(store.elements.map((element) => element.id)).toContain("a1");
    expect(store.page?.ink).toHaveLength(1);
    expect(store.canUndo).toBe(false);
  });

  it("leaves hidden ink alone", async () => {
    const { store, tools, use } = await bench();
    store.setUi({ layers: { ...store.ui.layers, ink: false } });
    use("eraser");
    drag(tools, at(1.5, 1.5), at(1.6, 1.6));
    expect(store.page?.ink).toHaveLength(1);
  });
});

describe("panning and the laser", () => {
  it("pans by the pointer travel with the middle button or while space is held, and ignores the right button", async () => {
    const { tools, panBy } = await bench();
    expect(tools.press(at(10, 10, { button: 1 }))).toBe("pan");
    tools.move(at(13, 9, { button: 1 }));
    tools.release(at(13, 9, { button: 1 }));
    expect(panBy).toHaveBeenCalledWith(30, -10);
    tools.setSpace(true);
    expect(tools.press(at(10, 10))).toBe("pan");
    tools.release(at(10, 10));
    tools.setSpace(false);
    expect(tools.press(at(10, 10, { button: 2 }))).toBe("none");
  });

  it("holds the laser trail, then fades it out and clears it", async () => {
    const { tools, use } = await bench();
    use("laser");
    drag(tools, at(22, 26), at(24, 26), at(26, 28));
    expect(tools.laser.strokes).toEqual([[[22, 26], [24, 26], [26, 28]]]);
    expect(tools.tickLaser(1000)).toBe(true);
    expect(tools.laser.fade).toBe(1);
    expect(tools.tickLaser(1450)).toBe(true);
    expect(tools.laser.fade).toBeCloseTo(0.5, 9);
    expect(tools.tickLaser(1700)).toBe(false);
    expect(tools.laser.strokes).toEqual([]);
  });
});
