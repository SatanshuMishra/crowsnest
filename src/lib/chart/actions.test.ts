import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createChartActions, type ActionEffects } from "./actions";
import { ChartCatalogStore } from "./catalog.svelte";
import { ChartStore } from "./store.svelte";
import type {
  ArrowElement,
  ChartCatalog,
  ChartShip,
  InkStroke,
  Library,
  Plan,
  PlanElement,
  RouteElement,
  ShipElement,
  TextElement,
} from "./types";

const backend = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: backend.invoke }));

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
  ships: [
    hull("PJSD012", "Shimakaze", {}),
    hull("PASC020", "Des Moines", { cls: "ca", conceal: 12.9, torp: [], radar: 9.9, main: 17.4 }),
  ],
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

const route: RouteElement = {
  id: "r1",
  kind: "route",
  points: [[10, 10], [15, 15]],
  color: "ally",
  width: 2,
  dash: "solid",
  head: "end",
  shipId: "s1",
};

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

const plan = (id: string, modeId: string, pageIds: string[]): Plan => ({
  id,
  name: id,
  mapId: "40_Test",
  modeId,
  team: 0,
  pageIds,
  updatedAt: 1,
});

function savedLibrary(): Library {
  return {
    version: 1,
    groups: [
      { id: "g1", name: "Clan", collapsed: false, planIds: ["plan-a"] },
      { id: "g2", name: "Scrims", collapsed: true, planIds: ["plan-b"] },
    ],
    plans: {
      "plan-a": plan("plan-a", "cvc_domination", ["p1", "p2"]),
      "plan-b": plan("plan-b", "domination_3point", ["p3"]),
    },
    pages: {
      p1: { id: "p1", name: "Spawn", clock: "20:00", elements: [shipAt("s1", 10, 10), route, arrow, note], ink: [stroke] },
      p2: { id: "p2", name: "Push", clock: "18:30", elements: [shipAt("s1", 14, 12)], ink: [] },
      p3: { id: "p3", name: "Opening", clock: "20:00", elements: [], ink: [] },
    },
  };
}

async function bench(library: Library = savedLibrary()) {
  backend.invoke.mockImplementation(async (command: string) => {
    if (command === "chart_catalog") return catalogData;
    if (command === "chart_library") return library;
    return undefined;
  });
  const catalog = new ChartCatalogStore();
  await catalog.load();
  const store = new ChartStore({ catalog, storage: null });
  await store.load();
  const effects = {
    toast: vi.fn<ActionEffects["toast"]>(),
    startTween: vi.fn<ActionEffects["startTween"]>(),
    clearRulers: vi.fn<ActionEffects["clearRulers"]>(),
  };
  return { store, actions: createChartActions(store, effects), effects };
}

const shipsOf = (list: PlanElement[]): ShipElement[] =>
  list.filter((element): element is ShipElement => element.kind === "ship");

beforeEach(() => {
  backend.invoke.mockReset();
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("addFleet", () => {
  it("lines up seven ships around the team anchor, destroyers ahead and battleships behind, facing right", async () => {
    const { store, actions } = await bench();
    actions.addFleet("ally");
    const fleet = store.selected;
    const placed = shipsOf(fleet).map((ship) => [ship.cls, ship.x, ship.y, ship.heading, ship.side]);
    const expected: [string, number, number][] = [
      ["dd", 11.56, 19.155],
      ["dd", 11.56, 20.845],
      ["ca", 10, 18.31],
      ["ca", 10, 20],
      ["ca", 10, 21.69],
      ["bb", 8.57, 19.155],
      ["bb", 8.57, 20.845],
    ];
    expect(placed).toHaveLength(7);
    expected.forEach(([cls, x, y], index) => {
      const [actualCls, actualX, actualY, heading, side] = placed[index] ?? [];
      expect([actualCls, heading, side]).toEqual([cls, 90, "ally"]);
      expect(actualX).toBeCloseTo(x, 6);
      expect(actualY).toBeCloseTo(y, 6);
    });
  });

  it("mirrors the friendly anchor for an enemy team with no caps of its own", async () => {
    const { store, actions } = await bench();
    actions.addFleet("enemy");
    const [lead] = shipsOf(store.selected);
    expect(lead).toMatchObject({ side: "enemy", cls: "dd", heading: 90 });
    expect(lead?.x).toBeCloseTo(31.56, 6);
  });

  it("falls back to the corners of the map when the mode has no team caps", async () => {
    const { store, actions } = await bench();
    store.openPlan("plan-b");
    actions.addFleet("ally");
    const cruiser = shipsOf(store.selected).find((ship) => ship.cls === "ca");
    expect([cruiser?.x, cruiser?.y]).toEqual([expect.closeTo(10, 6), expect.closeTo(10 - 1.69, 6)]);
    expect(cruiser?.heading).toBe(90);
  });

  it("gives a new fleet the default ship size", async () => {
    const { store, actions } = await bench();
    store.setUi({ draft: { ...store.ui.draft, size: 7 } });
    actions.addFleet("ally");
    expect(shipsOf(store.selected).map((ship) => ship.size)).toEqual(Array.from({ length: 7 }, () => 7));
  });
});

describe("selection actions", () => {
  it("copies the selection to the clipboard and says how much", async () => {
    const { store, actions, effects } = await bench();
    store.setUi({ selection: ["s1", "t1"] });
    expect(actions.copySelection()).toBe(true);
    expect(store.ui.clipboard?.map((element) => element.id)).toEqual(["s1", "t1"]);
    expect(effects.toast).toHaveBeenCalledWith({
      title: "Copied",
      body: "2 items. Paste on any page or plan with Ctrl+V.",
    });
  });

  it("cuts by copying and removing", async () => {
    const { store, actions } = await bench();
    store.setUi({ selection: ["t1"] });
    actions.copySelection(true);
    expect(store.elementById("t1")).toBeNull();
  });

  it("pastes fresh copies centred on the point and keeps a copied route on its copied ship", async () => {
    const { store, actions } = await bench();
    store.setUi({ selection: ["s1", "r1"] });
    actions.copySelection();
    expect(actions.paste([30, 30])).toBe(true);
    const [ship, path] = store.selected;
    expect(ship?.id).not.toBe("s1");
    const shift = 30 - 35 / 3;
    expect(ship).toMatchObject({ kind: "ship", x: expect.closeTo(10 + shift, 9), y: expect.closeTo(10 + shift, 9) });
    expect(path).toMatchObject({ kind: "route", shipId: ship?.id });
    expect(path?.kind === "route" && path.points[0]).toEqual(ship?.kind === "ship" && [ship.x, ship.y]);
  });

  it("duplicates the selection a little down and right and selects the copies", async () => {
    const { store, actions } = await bench();
    store.setUi({ selection: ["t1"] });
    actions.duplicateSelection();
    expect(store.selected).toEqual([expect.objectContaining({ kind: "text", at: [12.7, 8.7] })]);
    expect(store.elements).toHaveLength(5);
  });

  it("drags the start of an attached route along when its ship is nudged", async () => {
    const { store, actions } = await bench();
    store.setUi({ selection: ["s1"] });
    actions.nudge(1, -1);
    expect(store.elementById("r1")).toMatchObject({ points: [[11, 9], [15, 15]] });
  });

  it("turns selected ships and wraps the heading", async () => {
    const library = savedLibrary();
    const { store, actions } = await bench({
      ...library,
      pages: {
        ...library.pages,
        p1: { id: "p1", name: "Spawn", clock: "20:00", elements: [shipAt("s1", 1, 1, { heading: 350 })], ink: [] },
      },
    });
    store.setUi({ selection: ["s1"] });
    expect(actions.rotateSelection(20)).toBe(true);
    expect(store.elementById("s1")).toMatchObject({ x: 1, y: 1, heading: 10 });
  });

  it("turns a selected group around its centre so the formation keeps its shape", async () => {
    const library = savedLibrary();
    const ships = [shipAt("s1", 10, 10, { heading: 90 }), shipAt("s2", 14, 10, { heading: 90 })];
    const { store, actions } = await bench({
      ...library,
      pages: { ...library.pages, p1: { id: "p1", name: "Spawn", clock: "20:00", elements: ships, ink: [] } },
    });
    store.setUi({ selection: ["s1", "s2"] });
    expect(actions.rotateSelection(90)).toBe(true);
    const turned = shipsOf(store.elements).map((ship) => [ship.x, ship.y, ship.heading]);
    expect(turned).toEqual([
      [expect.closeTo(12, 6), expect.closeTo(8, 6), 180],
      [expect.closeTo(12, 6), expect.closeTo(12, 6), 180],
    ]);
  });

  it("does not turn a selection without ships", async () => {
    const { store, actions } = await bench();
    store.setUi({ selection: ["a1"] });
    expect(actions.rotateSelection(15)).toBe(false);
    expect(store.elementById("a1")).toMatchObject({ a: [2, 2], b: [6, 2] });
  });
});

describe("flipping the selection", () => {
  it("moves the selection to the other half of the map in place and keeps it selected", async () => {
    const { store, actions, effects } = await bench();
    const countBefore = store.elements.length;
    store.setUi({ selection: ["s1", "r1"] });
    expect(actions.flipSelection("topBottom")).toBe(true);
    expect(store.elements).toHaveLength(countBefore);
    expect(store.ui.selection).toEqual(["s1", "r1"]);
    const [ship] = shipsOf(store.selected);
    const route = store.selected.find((element): element is RouteElement => element.kind === "route");
    expect(ship).toMatchObject({ id: "s1", x: 10, y: 30, heading: 180 });
    expect(route).toMatchObject({ points: [[10, 30], [15, 25]], shipId: "s1" });
    expect(effects.toast).toHaveBeenCalledWith(expect.objectContaining({ title: "Flipped vertically" }));
  });

  it("titles a horizontal flip", async () => {
    const { store, actions, effects } = await bench();
    store.setUi({ selection: ["s1"] });
    actions.flipSelection("leftRight");
    expect(effects.toast).toHaveBeenCalledWith(expect.objectContaining({ title: "Flipped horizontally" }));
  });

  it("restores the original on undo", async () => {
    const { store, actions } = await bench();
    store.setUi({ selection: ["s1"] });
    actions.flipSelection("topBottom");
    store.undo();
    expect(store.elementById("s1")).toMatchObject({ x: 10, y: 10, heading: 0 });
  });

  it("turns a ship heading down and right into one heading up and right", async () => {
    const library = savedLibrary();
    const { store, actions } = await bench({
      ...library,
      pages: {
        ...library.pages,
        p1: { id: "p1", name: "Spawn", clock: "20:00", elements: [shipAt("s1", 6, 8, { heading: 135 })], ink: [] },
      },
    });
    store.setUi({ selection: ["s1"] });
    actions.flipSelection("topBottom");
    expect(shipsOf(store.selected)[0]).toMatchObject({ x: 6, y: 32, heading: 45 });
    actions.flipSelection("leftRight");
    expect(shipsOf(store.selected)[0]).toMatchObject({ x: 34, y: 32, heading: 315 });
  });

  it("does nothing with an empty selection", async () => {
    const { store, actions } = await bench();
    store.setUi({ selection: [] });
    expect(actions.flipSelection("leftRight")).toBe(false);
  });
});

describe("ship size", () => {
  it("sizes every ship on every page of the plan and makes it the default for new ships", async () => {
    const { store, actions, effects } = await bench();
    actions.sizeAllShips(8);
    const sizes = ["p1", "p2"].flatMap((id) => shipsOf(store.library.pages[id]?.elements ?? []).map((ship) => ship.size));
    expect(sizes).toEqual([8, 8]);
    expect(store.ui.draft.size).toBe(8);
    expect(effects.toast).toHaveBeenCalledWith(expect.objectContaining({ title: "Every ship is now size 8" }));
    store.undo();
    expect(shipsOf(store.elements)[0]?.size).toBeUndefined();
  });

  it("keeps the size within the scale", async () => {
    const { store, actions } = await bench();
    actions.sizeAllShips(40);
    expect(store.ui.draft.size).toBe(10);
  });
});

describe("ship and style actions", () => {
  it("switches a ring on for every selected ship unless all of them already show it", async () => {
    const library = savedLibrary();
    const ships = [shipAt("s1", 1, 1, { rings: ["detect"] }), shipAt("s2", 2, 2)];
    const { store, actions } = await bench({
      ...library,
      pages: { ...library.pages, p1: { id: "p1", name: "Spawn", clock: "20:00", elements: ships, ink: [] } },
    });
    actions.toggleRing(["s1", "s2"], "detect");
    expect(shipsOf(store.elements).map((ship) => ship.rings)).toEqual([["detect"], ["detect"]]);
    actions.toggleRing(["s1", "s2"], "detect");
    expect(shipsOf(store.elements).map((ship) => ship.rings)).toEqual([[], []]);
  });

  it("sets the hull of a ship, drops rings it cannot show and remembers it first", async () => {
    const { store, actions } = await bench();
    store.setUi({ recentShips: Array.from({ length: 12 }, (_, index) => `old-${index}`) });
    actions.patchShips(["s1"], { rings: ["detect", "torp"] });
    actions.assignShip("s1", "PASC020");
    expect(store.elementById("s1")).toMatchObject({ shipId: "PASC020", cls: "ca", rings: ["detect"] });
    expect(store.ui.recentShips).toHaveLength(12);
    expect(store.ui.recentShips[0]).toBe("PASC020");
  });

  it("restyles the selected drawings that carry each setting and leaves ships alone", async () => {
    const { store, actions } = await bench();
    store.setUi({ selection: ["s1", "a1", "t1"] });
    actions.setStyle({ color: "amber", width: 4 });
    expect(store.ui.style).toMatchObject({ color: "amber", width: 4 });
    expect(store.elementById("a1")).toMatchObject({ color: "amber", width: 4 });
    expect(store.elementById("t1")).toMatchObject({ color: "amber" });
    expect(store.elementById("t1")).not.toHaveProperty("width");
    expect(store.elementById("s1")).toEqual(shipAt("s1", 10, 10));
  });

  it("only remembers a style no selected drawing can take", async () => {
    const { store, actions } = await bench();
    store.setUi({ selection: ["t1"] });
    actions.setStyle({ head: "both" });
    expect(store.ui.style.head).toBe("both");
    expect(store.canUndo).toBe(false);
  });

  it("remembers the last drawing tool and arms ship placement", async () => {
    const { store, actions } = await bench();
    actions.setTool("circle");
    actions.setTool("ruler");
    expect(store.ui).toMatchObject({ tool: "ruler", lastDraw: "circle" });
    actions.armShip("enemy", "bb");
    expect(store.ui).toMatchObject({ tool: "ship", draft: { side: "enemy", cls: "bb", shipId: null, oneShot: true } });
  });

  it("flips a layer", async () => {
    const { store, actions } = await bench();
    actions.toggleLayer("onion");
    expect(store.ui.layers.onion).toBe(true);
  });
});

describe("page actions", () => {
  it("adds the next phase after the current page with the ships where they are", async () => {
    const { store, actions, effects } = await bench();
    actions.newPage("next");
    expect(store.page).toMatchObject({ name: "Phase 2", clock: "18:30", ink: [] });
    expect(store.elements.map((element) => element.id)).toEqual(["s1"]);
    expect(store.plan?.pageIds).toEqual(["p1", store.page?.id, "p2"]);
    expect(effects.toast).toHaveBeenCalledWith(
      expect.objectContaining({ title: "Next phase added with the ships where they are" }),
    );
  });

  it("duplicates a page with or without its ink", async () => {
    const { store, actions } = await bench();
    actions.newPage("copy-ink");
    expect(store.page).toMatchObject({ name: "Spawn copy", clock: "20:00", ink: [stroke] });
    store.openPage("p1");
    actions.newPage("copy");
    expect(store.page?.ink).toEqual([]);
    expect(store.elements).toHaveLength(4);
  });

  it("offers an undo that takes a new page away again", async () => {
    const { store, actions, effects } = await bench();
    actions.newPage("blank");
    effects.toast.mock.calls[0]?.[0].action?.run();
    expect(store.plan?.pageIds).toEqual(["p1", "p2"]);
    expect(store.page?.id).toBe("p1");
  });

  it("deletes a page and opens the one before it", async () => {
    const { store, actions, effects } = await bench();
    store.openPage("p2");
    actions.deletePage();
    expect(store.plan?.pageIds).toEqual(["p1"]);
    expect(store.library.pages.p2).toBeUndefined();
    expect(store.page?.id).toBe("p1");
    expect(effects.toast).toHaveBeenCalledWith(expect.objectContaining({ title: "Push deleted" }));
  });

  it("clears the only page of a plan instead of deleting it", async () => {
    const { store, actions } = await bench();
    store.openPlan("plan-b");
    store.addElements([shipAt("s5", 1, 1)]);
    actions.deletePage();
    expect(store.plan?.pageIds).toEqual(["p3"]);
    expect(store.elements).toEqual([]);
  });

  it("clears the plan but keeps the ink, and clears rulers", async () => {
    const { store, actions, effects } = await bench();
    actions.clearPage("plan");
    expect(store.page).toMatchObject({ elements: [], ink: [stroke] });
    expect(effects.clearRulers).toHaveBeenCalledOnce();
    expect(effects.toast).toHaveBeenLastCalledWith(expect.objectContaining({ title: "Plan cleared, ink kept" }));
  });

  it("says there is nothing to clear on an empty page", async () => {
    const { store, actions, effects } = await bench();
    store.openPlan("plan-b");
    actions.clearPage("all");
    expect(effects.toast).toHaveBeenCalledWith({ title: "Nothing to clear", body: "" });
    expect(store.canUndo).toBe(false);
  });

  it("moves a page within its plan", async () => {
    const { store, actions } = await bench();
    actions.movePage("p2", -1);
    expect(store.plan?.pageIds).toEqual(["p2", "p1"]);
    actions.movePage("p2", -1);
    expect(store.past).toHaveLength(1);
  });

  it("steps to the next page and animates from the elements it left", async () => {
    const { store, actions, effects } = await bench();
    const before = store.elements;
    expect(actions.gotoPage(1)).toBe(true);
    expect(store.page?.id).toBe("p2");
    expect(effects.startTween).toHaveBeenCalledWith(before, 420);
    expect(actions.gotoPage(1)).toBe(false);
    store.setUi({ present: true });
    actions.gotoPage(-1);
    expect(effects.startTween).toHaveBeenLastCalledWith(expect.any(Array), 750);
  });

  it("animates a jump to a neighbouring page only", async () => {
    const { store, actions, effects } = await bench();
    actions.showPage("p2");
    expect(effects.startTween).toHaveBeenCalledOnce();
    store.openPage("p1");
    actions.showPage("p1");
    expect(effects.startTween).toHaveBeenCalledOnce();
  });
});

describe("plan and group actions", () => {
  it("creates a plan named after its map and mode, first in its group, and opens it", async () => {
    const { store, actions } = await bench();
    const planId = actions.createPlan({ name: "", mapId: "40_Test", modeId: "cvc_domination", team: 1, groupId: "g2" });
    expect(store.plan).toMatchObject({ id: planId, name: "Test Bay · Clan battle", team: 1 });
    expect(store.page).toMatchObject({ name: "Spawn", clock: "20:00", elements: [] });
    expect(store.library.groups[1]).toMatchObject({ collapsed: false, planIds: [planId, "plan-b"] });
  });

  it("duplicates a plan with fresh pages right after the original", async () => {
    const { store, actions } = await bench();
    actions.duplicatePlan("plan-a");
    const copy = store.plan;
    expect(copy).toMatchObject({ name: "plan-a copy", mapId: "40_Test" });
    expect(store.library.groups[0]?.planIds).toEqual(["plan-a", copy?.id]);
    expect(copy?.pageIds).toHaveLength(2);
    expect(copy?.pageIds).not.toContain("p1");
    expect(store.elements.map((element) => element.id)).toEqual(["s1", "r1", "a1", "t1"]);
  });

  it("deletes a plan with its pages and opens the next plan", async () => {
    const { store, actions } = await bench();
    actions.deletePlan("plan-a");
    expect(store.library.plans["plan-a"]).toBeUndefined();
    expect(store.library.pages.p1).toBeUndefined();
    expect(store.plan?.id).toBe("plan-b");
  });

  it("leaves an untitled plan on the same map when the last plan goes, and undo brings the old one back", async () => {
    const library = savedLibrary();
    const { store, actions, effects } = await bench({
      ...library,
      groups: [{ id: "g1", name: "Clan", collapsed: false, planIds: ["plan-b"] }],
      plans: { "plan-b": plan("plan-b", "domination_3point", ["p3"]) },
      pages: { p3: { id: "p3", name: "Opening", clock: "20:00", elements: [], ink: [] } },
    });
    actions.deletePlan("plan-b");
    expect(store.plan).toMatchObject({ name: "Untitled plan", mapId: "40_Test", modeId: "domination_3point", team: 0 });
    expect(store.library.groups[0]?.planIds).toEqual([store.plan?.id]);
    effects.toast.mock.calls[0]?.[0].action?.run();
    expect(store.plan?.id).toBe("plan-b");
  });

  it("moves a plan in front of another one in a different group and opens that group", async () => {
    const { store, actions } = await bench();
    actions.movePlan("plan-a", "g2", "plan-b");
    expect(store.library.groups.map((group) => group.planIds)).toEqual([[], ["plan-a", "plan-b"]]);
    expect(store.library.groups[1]?.collapsed).toBe(false);
  });

  it("takes a plan out of every group to the top level, and leaves a top-level plan where it is", async () => {
    const { store, actions } = await bench();
    actions.movePlan("plan-a", null);
    expect(store.library.groups.map((group) => group.planIds)).toEqual([[], ["plan-b"]]);
    expect(store.library.plans["plan-a"]).toBeDefined();
    expect(store.past).toHaveLength(1);
    actions.movePlan("plan-a", null);
    expect(store.past).toHaveLength(1);
  });

  it("moves a top-level plan into a group", async () => {
    const library = savedLibrary();
    const { store, actions } = await bench({
      ...library,
      groups: [
        { id: "g1", name: "Clan", collapsed: false, planIds: [] },
        { id: "g2", name: "Scrims", collapsed: true, planIds: ["plan-b"] },
      ],
    });
    actions.movePlan("plan-a", "g2", "plan-b");
    expect(store.library.groups.map((group) => group.planIds)).toEqual([[], ["plan-a", "plan-b"]]);
  });

  it("refuses to delete the last group", async () => {
    const library = savedLibrary();
    const groups = [{ id: "g1", name: "Clan", collapsed: false, planIds: ["plan-a", "plan-b"] }];
    const { store, actions, effects } = await bench({ ...library, groups });
    actions.deleteGroup("g1");
    expect(store.library.groups).toHaveLength(1);
    expect(effects.toast).toHaveBeenCalledWith({ title: "Keep one group", body: "New plans go into a group, so the list always keeps one.", tone: "error" });
  });

  it("moves the plans of a deleted group to the first group left", async () => {
    const { store, actions, effects } = await bench();
    actions.deleteGroup("g1");
    expect(store.library.groups).toEqual([expect.objectContaining({ id: "g2", planIds: ["plan-b", "plan-a"] })]);
    expect(effects.toast).toHaveBeenCalledWith(
      expect.objectContaining({ title: "Clan removed", body: "Its plans moved to Scrims." }),
    );
  });

  it("collapses a group without adding an undo step", async () => {
    const { store, actions } = await bench();
    const groupId = actions.createGroup("Tournament");
    actions.updateGroup(groupId, { collapsed: true }, false);
    expect(store.library.groups.at(-1)).toMatchObject({ name: "Tournament", collapsed: true });
    expect(store.past).toHaveLength(1);
  });

  it("clears rulers when a plan moves to another map", async () => {
    const { store, actions, effects } = await bench();
    actions.setPlanSetup("plan-a", { team: 1 });
    expect(effects.clearRulers).not.toHaveBeenCalled();
    actions.setPlanSetup("plan-a", { mapId: "41_Other", modeId: "armsrace" });
    expect(store.library.plans["plan-a"]).toMatchObject({ mapId: "41_Other", modeId: "armsrace", team: 1 });
    expect(effects.clearRulers).toHaveBeenCalledOnce();
  });
});
