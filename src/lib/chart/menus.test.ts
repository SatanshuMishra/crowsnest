import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createChartActions, type ActionEffects } from "./actions";
import { ChartCatalogStore } from "./catalog.svelte";
import { createMenus, type MenuBoard, type MenuContext } from "./menus";
import { MAX_ITEMS } from "./radial";
import { overlays } from "./overlays.svelte";
import { ChartStore } from "./store.svelte";
import type { ArrowElement, ChartCatalog, ChartShip, Library, MarkerElement, PlanElement, ShipElement, TextElement } from "./types";
import type { RadialItem } from "./ui-types";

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
  layouts: [],
  ships: [
    hull("PJSD012", "Shimakaze", {}),
    hull("PRSD110", "Grozovoy", { radar: 7.5 }),
    hull("PJSD009", "Kagero", { tier: 9 }),
    hull("PASC020", "Des Moines", { cls: "ca", conceal: 12.9, torp: [], radar: 9.9, main: 17.4 }),
  ],
};

const ship = (id: string, patch: Partial<ShipElement> = {}): ShipElement => ({
  id,
  kind: "ship",
  side: "ally",
  cls: "dd",
  shipId: null,
  label: "",
  heading: 0,
  x: 10,
  y: 10,
  rings: [],
  build: "concealed",
  state: "active",
  ...patch,
});

const arrow = (id: string, patch: Partial<ArrowElement> = {}): ArrowElement => ({
  id,
  kind: "arrow",
  a: [2, 2],
  b: [6, 2],
  control: null,
  color: "ally",
  width: 2.5,
  dash: "solid",
  head: "end",
  ...patch,
});

const note: TextElement = { id: "t1", kind: "text", at: [12, 8], text: "Smoke here", color: "ink", size: "md" };
const flag: MarkerElement = { id: "m1", kind: "marker", at: [20, 20], icon: "flag", color: "amber" };

function library(elements: PlanElement[]): Library {
  return {
    version: 1,
    groups: [{ id: "g1", name: "Clan", collapsed: false, planIds: ["plan-a"] }],
    plans: {
      "plan-a": { id: "plan-a", name: "Plan A", mapId: "40_Test", modeId: "free", team: 0, pageIds: ["p1", "p2"], updatedAt: 1 },
    },
    pages: {
      p1: { id: "p1", name: "Spawn", clock: "20:00", elements, ink: [] },
      p2: { id: "p2", name: "Push", clock: "18:30", elements: [], ink: [] },
    },
  };
}

async function bench(elements: PlanElement[] = []) {
  backend.invoke.mockImplementation(async (command: string) => {
    if (command === "chart_catalog") return catalogData;
    if (command === "chart_library") return library(elements);
    return undefined;
  });
  const catalog = new ChartCatalogStore();
  await catalog.load();
  const store = new ChartStore({ catalog, storage: null });
  await store.load();
  const effects: ActionEffects = { toast: vi.fn(), startTween: vi.fn(), clearRulers: vi.fn() };
  const actions = createChartActions(store, effects);
  const board = {
    fit: vi.fn<MenuBoard["fit"]>(),
    startRouteFrom: vi.fn<MenuBoard["startRouteFrom"]>(),
  };
  const menus = createMenus({ store, actions, board, overlays });
  return { store, board, menus, actions };
}

const at = (id: string | null): MenuContext => ({ id, world: [12, 14], clientX: 300, clientY: 200 });

const labels = (items: readonly RadialItem[]): string[] => items.map((item) => item.label);

function item(items: readonly RadialItem[] | undefined, ...path: string[]): RadialItem {
  const [head, ...rest] = path;
  const found = items?.find((entry) => entry.label === head);
  if (!found) throw new Error(`No item ${head} in ${labels(items ?? []).join(", ")}`);
  return rest.length ? item(found.children, ...rest) : found;
}

beforeEach(() => {
  backend.invoke.mockReset();
  overlays.closeAll();
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("the board menu", () => {
  it("offers eight wedges, ending in Select all until something is copied, then Paste here", async () => {
    const { store, menus } = await bench([ship("s1")]);
    const empty = menus.menuFor(at(null));
    expect(empty.title).toBe("");
    expect(labels(empty.items)).toEqual(["Add ship", "Marker", "Draw", "Page", "Ink", "View", "Ruler", "Select all"]);

    store.setUi({ clipboard: [ship("s1")] });
    const paste = item(menus.menuFor(at(null)).items, "Paste here");
    paste.run?.();
    const pasted = store.selected[0];
    expect(pasted).toMatchObject({ kind: "ship", x: 12, y: 14 });
  });

  it("opens the Ink ring on the pen and the eraser", async () => {
    const { store, menus } = await bench([ship("s1")]);
    const ring = item(menus.menuFor(at(null)).items, "Ink").children;
    expect(labels(ring ?? []).slice(0, 3)).toEqual(["Ink pen", "Eraser", "Laser"]);
    item(ring, "Ink pen").run?.();
    expect(store.ui.tool).toBe("ink");
    item(ring, "Eraser").run?.();
    expect(store.ui.tool).toBe("eraser");
  });

  it("arms a ship of the chosen class and side from Add ship", async () => {
    const { store, menus } = await bench();
    const enemy = item(menus.menuFor(at(null)).items, "Add ship", "Enemy");
    expect(labels(enemy.children ?? [])).toEqual(["Destroyer", "Cruiser", "Battleship", "Carrier", "Submarine", "By name", "Full fleet"]);
    item(enemy.children, "Battleship").run?.();
    expect(store.ui.tool).toBe("ship");
    expect(store.ui.draft).toMatchObject({ side: "enemy", cls: "bb", shipId: null });
  });

  it("opens the ship picker at the click for By name and arms the ship picked there", async () => {
    const { store, menus } = await bench();
    item(menus.menuFor(at(null)).items, "Add ship", "Friendly", "By name").run?.();
    const request = overlays.shipPicker;
    expect(request).toMatchObject({ at: [300, 200], side: "ally", cls: null });
    request?.onPick("PASC020");
    expect(store.ui.draft).toMatchObject({ side: "ally", cls: "ca", shipId: "PASC020" });
  });

  it("drops a marker where the menu opened, in the current colour, and selects it", async () => {
    const { store, menus } = await bench();
    store.setUi({ style: { ...store.ui.style, color: "violet" } });
    item(menus.menuFor(at(null)).items, "Marker", "Smoke").run?.();
    expect(store.selected).toEqual([expect.objectContaining({ kind: "marker", at: [12, 14], icon: "smoke", color: "violet" })]);
  });

  it("arms the ruler so the next click picks its start, and fits the map through the board", async () => {
    const { store, board, menus } = await bench();
    const items = menus.menuFor(at(null)).items;
    item(items, "Ruler").run?.();
    item(items, "View", "Fit map").run?.();
    expect(store.ui.tool).toBe("ruler");
    expect(board.fit).toHaveBeenCalledOnce();
  });

  it("keeps layer toggles open and shows their new state when the ring is read again", async () => {
    const { store, menus } = await bench();
    const view = item(menus.menuFor(at(null)).items, "View");
    const grid = item(view.children, "Grid");
    expect(grid).toMatchObject({ keep: true, checked: true });
    grid.run?.();
    expect(store.ui.layers.grid).toBe(false);
    expect(item(view.children, "Grid").checked).toBe(false);
  });

  it("enters present mode with nothing selected", async () => {
    const { store, menus } = await bench([ship("s1")]);
    store.setUi({ selection: ["s1"] });
    item(menus.menuFor(at(null)).items, "View", "Present").run?.();
    expect(store.ui.present).toBe(true);
    expect(store.ui.selection).toEqual([]);
  });
});

describe("the present menu", () => {
  it("replaces every other menu with seven presenting wedges, whatever is under the pointer", async () => {
    const { store, menus } = await bench([ship("s1")]);
    store.setUi({ present: true });
    const menu = menus.menuFor(at("s1"));
    expect(menu.title).toBe("Present");
    expect(labels(menu.items)).toEqual(["Laser", "Next", "Ink pen", "Exit", "Clear ink", "Eraser", "Previous"]);
    item(menu.items, "Eraser").run?.();
    expect(store.ui.tool).toBe("eraser");
    item(menu.items, "Next").run?.();
    expect(store.ui.pageId).toBe("p2");
    item(menu.items, "Exit").run?.();
    expect(store.ui.present).toBe(false);
  });
});

describe("the ship menu", () => {
  it("names a placed ship by tier and name, or by side and class before one is chosen", async () => {
    const { store, menus } = await bench([ship("s1", { shipId: "PJSD012" }), ship("s2", { side: "enemy", cls: "cv" })]);
    store.setUi({ selection: ["s1"] });
    expect(menus.menuFor(at("s1")).title).toBe("X Shimakaze");
    store.setUi({ selection: ["s2"] });
    const menu = menus.menuFor(at("s2"));
    expect(menu.title).toBe("Enemy aircraft carrier");
    expect(labels(menu.items)).toEqual(["Ship", "Ranges", "Heading", "Status", "Delete", "Route", "Label", "Edit"]);
  });

  it("offers recent ships of the class first, then tier X and above, and marks the one assigned", async () => {
    const { store, menus } = await bench([ship("s1", { shipId: "PRSD110" })]);
    store.setUi({ selection: ["s1"], recentShips: ["PJSD009", "PASC020"] });
    const choices = item(menus.menuFor(at("s1")).items, "Ship").children ?? [];
    expect(labels(choices)).toEqual(["Kagero", "Grozovoy", "Shimakaze", "Search"]);
    expect(choices.filter((choice) => choice.checked).map((choice) => choice.label)).toEqual(["Grozovoy"]);
    item(choices, "Shimakaze").run?.();
    expect(store.elementById("s1")).toMatchObject({ shipId: "PJSD012" });
  });

  it("toggles range rings in place and offers All off once one is shown", async () => {
    const { store, menus } = await bench([ship("s1", { shipId: "PRSD110" })]);
    store.setUi({ selection: ["s1"] });
    const ranges = item(menus.menuFor(at("s1")).items, "Ranges");
    expect(labels(ranges.children ?? [])).toEqual(["Detection", "Air detect", "Guns", "Torpedoes", "Radar"]);
    const radar = item(ranges.children, "Radar");
    expect(radar.keep).toBe(true);
    radar.run?.();
    expect(store.elementById("s1")).toMatchObject({ rings: ["radar"] });
    const again = ranges.children ?? [];
    expect(item(again, "Radar").checked).toBe(true);
    item(again, "All off").run?.();
    expect(store.elementById("s1")).toMatchObject({ rings: [] });
  });

  it("turns the ship to a compass point and sets whether it is spotted", async () => {
    const { store, menus } = await bench([ship("s1")]);
    store.setUi({ selection: ["s1"] });
    const items = menus.menuFor(at("s1")).items;
    expect(labels(item(items, "Heading").children ?? [])).toEqual(["N", "NE", "E", "SE", "S", "SW", "W", "NW"]);
    item(items, "Heading", "SW").run?.();
    item(items, "Status", "Unspotted").run?.();
    expect(store.elementById("s1")).toMatchObject({ heading: 225, state: "unspotted" });
  });

  it("starts a route from the ship and edits its label where the menu opened", async () => {
    const { store, board, menus } = await bench([ship("s1")]);
    store.setUi({ selection: ["s1"] });
    const items = menus.menuFor(at("s1")).items;
    item(items, "Route").run?.();
    item(items, "Label").run?.();
    expect(board.startRouteFrom).toHaveBeenCalledWith("s1");
    expect(overlays.label).toEqual({ elementId: "s1", at: [300, 200] });
  });

  it("switches side or class from Edit and drops a chosen ship that no longer fits", async () => {
    const { store, menus } = await bench([ship("s1", { shipId: "PJSD012" })]);
    store.setUi({ selection: ["s1"] });
    const edit = item(menus.menuFor(at("s1")).items, "Edit");
    expect(labels(edit.children ?? [])).toEqual(["Duplicate", "Copy", "Make enemy", "CA", "BB", "CV", "SS"]);
    item(edit.children, "Make enemy").run?.();
    item(edit.children, "BB").run?.();
    expect(store.elementById("s1")).toMatchObject({ side: "enemy", cls: "bb", shipId: null });
  });
});

describe("the drawing menu", () => {
  it("offers only the styles a drawing has", async () => {
    const { store, menus } = await bench([arrow("a1"), note, flag]);
    store.setUi({ selection: ["a1"] });
    const line = menus.menuFor(at("a1"));
    expect(line.title).toBe("Arrow");
    expect(labels(line.items)).toEqual(["Colour", "Style", "Width", "Ends", "Delete", "Duplicate", "Copy"]);
    store.setUi({ selection: ["t1"] });
    const text = menus.menuFor(at("t1"));
    expect(text.title).toBe("Note");
    expect(labels(text.items)).toEqual(["Colour", "Size", "Delete", "Duplicate", "Copy"]);
    store.setUi({ selection: ["m1"] });
    expect(labels(menus.menuFor(at("m1")).items)).toEqual(["Colour", "Delete", "Duplicate", "Marker", "Copy"]);
  });

  it("calls a headless arrow a line and straightens a curved one", async () => {
    const { store, menus } = await bench([arrow("a1", { head: "none", control: [4, 6] })]);
    store.setUi({ selection: ["a1"] });
    const menu = menus.menuFor(at("a1"));
    expect(menu.title).toBe("Line");
    item(menu.items, "Straighten").run?.();
    expect(store.elementById("a1")).toMatchObject({ control: null });
  });

  it("marks the current colour, width and size and applies a new one to the selection", async () => {
    const { store, menus } = await bench([arrow("a1"), note]);
    store.setUi({ selection: ["a1"] });
    const items = menus.menuFor(at("a1")).items;
    const colours = item(items, "Colour").children ?? [];
    expect(labels(colours)).toEqual(["Ink", "Friendly", "Enemy", "Amber", "Violet", "Blue", "Signal"]);
    expect(item(colours, "Friendly")).toMatchObject({ checked: true, swatch: "var(--plan-ally)" });
    expect(item(colours, "Signal").swatch).toBe("var(--laser)");
    expect(item(items, "Width", "Regular").checked).toBe(true);
    item(colours, "Enemy").run?.();
    item(items, "Width", "Bold").run?.();
    expect(store.elementById("a1")).toMatchObject({ color: "enemy", width: 4 });

    store.setUi({ selection: ["t1"] });
    item(menus.menuFor(at("t1")).items, "Size", "Large").run?.();
    expect(store.elementById("t1")).toMatchObject({ size: "lg" });
  });

  it("swaps a marker for another kind", async () => {
    const { store, menus } = await bench([flag]);
    store.setUi({ selection: ["m1"] });
    const marker = item(menus.menuFor(at("m1")).items, "Marker");
    expect(marker.icon).toBe("flag");
    expect(item(marker.children, "Rally").checked).toBe(true);
    item(marker.children, "Danger").run?.();
    expect(store.elementById("m1")).toMatchObject({ icon: "attention" });
  });
});

describe("the multi-selection menu", () => {
  it("counts the selection and offers ship wedges only for ships and colour only for drawings", async () => {
    const { store, menus } = await bench([ship("s1"), ship("s2"), arrow("a1")]);
    store.setUi({ selection: ["s1", "s2"] });
    const ships = menus.menuFor(at("s1"));
    expect(ships.title).toBe("2 selected");
    expect(labels(ships.items)).toEqual(["Ranges", "Heading", "Status", "Delete", "Turn", "Edit", "Deselect"]);
    store.setUi({ selection: ["s1", "a1"] });
    expect(labels(menus.menuFor(at("a1")).items)).toEqual([
      "Ranges",
      "Heading",
      "Status",
      "Colour",
      "Delete",
      "Turn",
      "Edit",
      "Deselect",
    ]);
    item(menus.menuFor(at("a1")).items, "Deselect").run?.();
    expect(store.ui.selection).toEqual([]);
  });

  it("turns the group by signed degrees and keeps the ring open", async () => {
    const { store, menus, actions } = await bench([ship("s1"), ship("s2")]);
    const rotate = vi.spyOn(actions, "rotateSelection").mockImplementation(() => true);
    store.setUi({ selection: ["s1", "s2"] });
    const turn = item(menus.menuFor(at("s1")).items, "Turn");
    expect(turn.children?.every((step) => step.keep)).toBe(true);
    expect(turn.children?.length).toBeLessThanOrEqual(MAX_ITEMS);
    const expected: [string, number][] = [
      ["Left 90°", -90],
      ["Left 45°", -45],
      ["Left 15°", -15],
      ["Right 15°", 15],
      ["Right 45°", 45],
      ["Right 90°", 90],
      ["Half turn", 180],
    ];
    for (const [label, degrees] of expected) {
      item(turn.children, label).run?.();
      expect(rotate).toHaveBeenLastCalledWith(degrees);
    }
    rotate.mockRestore();
  });

  it("offers no turn without a ship", async () => {
    const { store, menus } = await bench([arrow("a1"), arrow("a2")]);
    store.setUi({ selection: ["a1", "a2"] });
    expect(labels(menus.menuFor(at("a1")).items)).toEqual(["Colour", "Delete", "Edit", "Deselect"]);
  });

  it("edits the selection from one ring: duplicate, flip both ways and copy", async () => {
    const { store, menus, actions } = await bench([ship("s1"), ship("s2")]);
    store.setUi({ selection: ["s1", "s2"] });
    const edit = item(menus.menuFor(at("s1")).items, "Edit");
    expect(edit.children?.length).toBeLessThanOrEqual(MAX_ITEMS);
    const flip = vi.spyOn(actions, "flipSelection").mockImplementation(() => true);
    item(edit.children, "Flip vertically").run?.();
    expect(flip).toHaveBeenLastCalledWith("topBottom");
    item(edit.children, "Flip horizontally").run?.();
    expect(flip).toHaveBeenLastCalledWith("leftRight");
    flip.mockRestore();
    item(edit.children, "Copy").run?.();
    expect(store.ui.clipboard).toHaveLength(2);
    store.setUi({ selection: ["s1", "s2"] });
    item(menus.menuFor(at("s1")).items, "Edit", "Duplicate").run?.();
    expect(store.elements).toHaveLength(4);
  });

  it("toggles a ring on every selected ship that has the range and counts the rest as done", async () => {
    const { store, menus } = await bench([ship("s1", { shipId: "PRSD110" }), ship("s2", { shipId: "PJSD012" })]);
    store.setUi({ selection: ["s1", "s2"] });
    const ranges = item(menus.menuFor(at("s1")).items, "Ranges");
    item(ranges.children, "Radar").run?.();
    expect(store.elementById("s1")).toMatchObject({ rings: ["radar"] });
    expect(store.elementById("s2")).toMatchObject({ rings: [] });
    expect(item(ranges.children, "Radar").checked).toBe(true);
  });
});

describe("openBoardMenu", () => {
  it("selects the element under the pointer and opens its menu on the radial, captured for a flick", async () => {
    const { store, menus } = await bench([ship("s1"), arrow("a1")]);
    store.setUi({ selection: ["a1"] });
    menus.openBoardMenu({ ...at("s1"), pointerId: 7, dragging: true });
    expect(store.ui.selection).toEqual(["s1"]);
    expect(overlays.radial).toMatchObject({ x: 300, y: 200, title: "Friendly destroyer", pointerId: 7, dragging: true });
  });

  it("clears the selection when opened on empty water, and keeps it while presenting", async () => {
    const { store, menus } = await bench([ship("s1")]);
    store.setUi({ selection: ["s1"] });
    menus.openBoardMenu({ ...at(null), pointerId: 3, dragging: false });
    expect(store.ui.selection).toEqual([]);
    expect(overlays.radial).toMatchObject({ title: "", pointerId: null, dragging: false });

    store.setUi({ selection: ["s1"], present: true });
    menus.openBoardMenu({ ...at(null), pointerId: null, dragging: false });
    expect(store.ui.selection).toEqual(["s1"]);
  });
});
