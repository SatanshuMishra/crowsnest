import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ChartCatalogStore } from "./catalog.svelte";
import {
  ChartStore,
  HISTORY_LIMIT,
  INVALID_LIBRARY_MESSAGE,
  SESSION_KEY,
  parseLibrary,
  type KeyValueStorage,
} from "./store.svelte";
import type { ChartCatalog, Library, Page, Plan, PlanElement, RouteElement, ShipElement } from "./types";

const backend = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: backend.invoke }));

const catalogData: ChartCatalog = {
  build: 1,
  state: "ready",
  maps: [{ id: "52_Britain", name: "Crash Zone Alpha", imageKm: 42, km: 42 }],
  layouts: [
    {
      mapId: "52_Britain",
      modeId: "cvc_domination",
      caps: [{ letter: "A", x: 8, y: 24, r: 3, base: false, team: -1 }],
    },
  ],
  ships: [],
};

function shipAt(id: string, x: number, y: number): ShipElement {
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

function routeFrom(id: string, points: RouteElement["points"], shipId: string | null): RouteElement {
  return { id, kind: "route", points, color: "ally", width: 2, dash: "solid", head: "end", shipId };
}

function page(id: string, elements: PlanElement[] = []): Page {
  return { id, name: id, clock: "20:00", elements, ink: [] };
}

const planA: Plan = {
  id: "plan-a",
  name: "North push",
  mapId: "52_Britain",
  modeId: "cvc_domination",
  team: 0,
  pageIds: ["page-a1"],
  updatedAt: 1,
};

const planB: Plan = {
  id: "plan-b",
  name: "South hold",
  mapId: "52_Britain",
  modeId: "armsrace",
  team: 1,
  pageIds: ["page-b1", "page-b2"],
  updatedAt: 2,
};

function savedLibrary(): Library {
  return {
    version: 1,
    groups: [{ id: "g1", name: "Clan battles", collapsed: false, planIds: ["plan-a", "plan-b"] }],
    plans: { "plan-a": planA, "plan-b": planB },
    pages: {
      "page-a1": page("page-a1", [shipAt("s1", 10, 10), routeFrom("r1", [[10.01, 10], [20, 20]], null)]),
      "page-b1": page("page-b1"),
      "page-b2": page("page-b2", [shipAt("s2", 5, 5)]),
    },
  };
}

function memoryStorage(seed: Record<string, string> = {}): KeyValueStorage & { entries: Map<string, string> } {
  const entries = new Map(Object.entries(seed));
  return {
    entries,
    getItem: (key) => entries.get(key) ?? null,
    setItem: (key, value) => {
      entries.set(key, value);
    },
  };
}

function answer(library: unknown, save: () => Promise<void> = async () => undefined): void {
  backend.invoke.mockImplementation(async (command: string) => {
    if (command === "chart_catalog") return catalogData;
    if (command === "chart_library") return library;
    if (command === "chart_save_library") return save();
    throw new Error(`unexpected command ${command}`);
  });
}

async function openStore(library: unknown, storage: KeyValueStorage | null = null): Promise<ChartStore> {
  answer(library);
  const catalog = new ChartCatalogStore();
  await catalog.load();
  const store = new ChartStore({ catalog, storage });
  await store.load();
  return store;
}

const saves = (): Library[] =>
  backend.invoke.mock.calls.flatMap(([command, args]) =>
    command === "chart_save_library" ? [(args as { library: Library }).library] : [],
  );

const relabelled =
  (label: string) =>
  (element: PlanElement): PlanElement =>
    element.kind === "ship" ? { ...element, label } : element;

const renamed = (name: string) => (library: Library): Library => ({
  ...library,
  groups: library.groups.map((group, index) => (index === 0 ? { ...group, name } : group)),
});

beforeEach(() => {
  backend.invoke.mockReset();
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("loading the library", () => {
  it("starts a first visit with one empty group named Plans and saves nothing yet", async () => {
    const store = await openStore(null);
    expect(store.status).toBe("ready");
    expect(store.library.groups).toEqual([expect.objectContaining({ name: "Plans", planIds: [] })]);
    expect(store.library.plans).toEqual({});
    expect(store.plan).toBeNull();
    await store.flush();
    expect(saves()).toEqual([]);
    expect(store.saveState).toBe("idle");
  });

  it("opens the first plan of the first group on its first page", async () => {
    const store = await openStore(savedLibrary());
    expect(store.plan?.id).toBe("plan-a");
    expect(store.page?.id).toBe("page-a1");
  });

  it("attaches a route that starts on a ship and pins its first point there", async () => {
    const store = await openStore(savedLibrary());
    expect(store.elementById("r1")).toMatchObject({ shipId: "s1", points: [[10, 10], [20, 20]] });
  });

  it("opens empty with a message and leaves the file alone until the player changes something", async () => {
    const store = await openStore({ ...savedLibrary(), version: 2 });
    expect(store.loadError).toBe(INVALID_LIBRARY_MESSAGE);
    expect(store.library.plans).toEqual({});
    await vi.advanceTimersByTimeAsync(5000);
    await store.flush();
    expect(saves()).toEqual([]);
    store.change(renamed("Scrims"));
    await vi.advanceTimersByTimeAsync(600);
    expect(saves()).toHaveLength(1);
  });

  it("a rejected library is never overwritten: the first save sets the old file aside", async () => {
    const store = await openStore({ ...savedLibrary(), version: 2 });
    store.change(renamed("Scrims"));
    await vi.advanceTimersByTimeAsync(600);
    store.change(renamed("Ranked"));
    await vi.advanceTimersByTimeAsync(600);
    const asked = backend.invoke.mock.calls.flatMap(([command, args]) =>
      command === "chart_save_library" ? [(args as { setAside: boolean }).setAside] : [],
    );
    expect(asked).toEqual([true, false]);
  });

  it("sets the old file aside after a read failure too, and only once a save succeeds", async () => {
    let failing = true;
    backend.invoke.mockImplementation(async (command: string) => {
      if (command === "chart_library") throw "The file is in use.";
      if (command === "chart_save_library" && failing) throw "Disk full.";
      return command === "chart_save_library" ? undefined : catalogData;
    });
    const store = new ChartStore({ catalog: new ChartCatalogStore(), storage: null });
    await store.load();
    store.change(renamed("Scrims"));
    await vi.advanceTimersByTimeAsync(600);
    failing = false;
    store.change(renamed("Ranked"));
    await vi.advanceTimersByTimeAsync(600);
    store.change(renamed("Clan"));
    await vi.advanceTimersByTimeAsync(600);
    const asked = backend.invoke.mock.calls.flatMap(([command, args]) =>
      command === "chart_save_library" ? [(args as { setAside: boolean }).setAside] : [],
    );
    expect(asked).toEqual([true, true, false]);
  });

  it("explains a library the backend could not read", async () => {
    backend.invoke.mockImplementation(async (command: string) => {
      if (command === "chart_library") throw "Access is denied.";
      return catalogData;
    });
    const store = new ChartStore({ catalog: new ChartCatalogStore(), storage: null });
    await store.load();
    expect(store.loadError).toContain("Access is denied.");
    expect(store.status).toBe("ready");
  });
});

describe("parseLibrary", () => {
  it("accepts a well-formed library", () => {
    expect(parseLibrary(savedLibrary())).toEqual(savedLibrary());
  });

  it("rejects a plan whose page is missing or a group whose plan is missing", () => {
    const library = savedLibrary();
    const pages = Object.fromEntries(Object.entries(library.pages).filter(([id]) => id !== "page-b2"));
    expect(parseLibrary({ ...library, pages })).toBeNull();
    const groups = [{ id: "g1", name: "Clan", collapsed: false, planIds: ["plan-a", "plan-z"] }];
    expect(parseLibrary({ ...library, groups })).toBeNull();
  });

  it("rejects a malformed element and a page filed under another id", () => {
    const library = savedLibrary();
    const broken = { ...page("page-b1"), elements: [{ id: "x", kind: "ship" }] };
    expect(parseLibrary({ ...library, pages: { ...library.pages, "page-b1": broken } })).toBeNull();
    expect(parseLibrary({ ...library, pages: { ...library.pages, "page-b1": page("page-zz") } })).toBeNull();
  });
});

describe("session preferences", () => {
  it("restores the last plan, page and view settings and ignores values it does not understand", async () => {
    const storage = memoryStorage({
      [SESSION_KEY]: JSON.stringify({
        planId: "plan-b",
        pageId: "page-b2",
        layers: { grid: false, caps: "yes" },
        mapTone: "natural",
        style: { color: "plaid", width: 4 },
        recentShips: ["PJSD012"],
      }),
    });
    const store = await openStore(savedLibrary(), storage);
    expect(store.page?.id).toBe("page-b2");
    expect(store.ui.layers).toMatchObject({ grid: false, caps: true, ranges: true });
    expect(store.ui.mapTone).toBe("natural");
    expect(store.ui.style).toMatchObject({ color: "ink", width: 4 });
    expect(store.ui.recentShips).toEqual(["PJSD012"]);
  });

  it("falls back to the first plan when the remembered one is gone", async () => {
    const storage = memoryStorage({ [SESSION_KEY]: JSON.stringify({ planId: "plan-gone", pageId: "page-b2" }) });
    const store = await openStore(savedLibrary(), storage);
    expect(store.plan?.id).toBe("plan-a");
    expect(store.page?.id).toBe("page-a1");
  });

  it("writes preferences to local storage shortly after they change, never the library", async () => {
    const storage = memoryStorage();
    const store = await openStore(savedLibrary(), storage);
    store.setUi({ mapTone: "natural" });
    store.change(renamed("Scrims"));
    await vi.advanceTimersByTimeAsync(1000);
    expect([...storage.entries.keys()]).toEqual([SESSION_KEY]);
    const session: unknown = JSON.parse(storage.entries.get(SESSION_KEY) ?? "{}");
    expect(session).toMatchObject({ planId: "plan-a", pageId: "page-a1", mapTone: "natural" });
    expect(session).not.toHaveProperty("plans");
    expect(session).not.toHaveProperty("pages");
  });
});

describe("history", () => {
  it("undoes and redoes a change", async () => {
    const store = await openStore(savedLibrary());
    store.change(renamed("Scrims"));
    expect(store.undo()).toBe(true);
    expect(store.library.groups[0]?.name).toBe("Clan battles");
    expect(store.redo()).toBe(true);
    expect(store.library.groups[0]?.name).toBe("Scrims");
    expect(store.redo()).toBe(false);
  });

  it("keeps the last 150 steps", async () => {
    const store = await openStore(savedLibrary());
    Array.from({ length: HISTORY_LIMIT + 10 }, (_, step) => step).forEach((step) => store.change(renamed(`Step ${step}`)));
    expect(store.past).toHaveLength(HISTORY_LIMIT);
    expect(store.past[0]?.groups[0]?.name).toBe("Step 9");
  });

  it("turns everything between begin and end into one step", async () => {
    const store = await openStore(savedLibrary());
    store.begin();
    store.updateElements(["s1"], relabelled("one"));
    store.updateElements(["s1"], relabelled("two"));
    store.end();
    expect(store.past).toHaveLength(1);
    store.undo();
    expect(store.elementById("s1")).toMatchObject({ label: "" });
  });

  it("leaves history alone for a change that asks not to be recorded", async () => {
    const store = await openStore(savedLibrary());
    store.change(renamed("Collapsed"), { record: false });
    expect(store.canUndo).toBe(false);
  });

  it("drops a selection that undo took away and returns to a page that still exists", async () => {
    const store = await openStore(savedLibrary());
    store.change((library) => ({
      ...library,
      pages: { ...library.pages, "page-a2": page("page-a2", [shipAt("s9", 1, 1)]) },
      plans: { ...library.plans, "plan-a": { ...planA, pageIds: ["page-a1", "page-a2"] } },
    }));
    store.openPage("page-a2");
    store.setUi({ selection: ["s9"] });
    store.undo();
    expect(store.page?.id).toBe("page-a1");
    expect(store.ui.selection).toEqual([]);
  });
});

describe("editing the page", () => {
  it("drags the first point of an attached route along when its ship moves", async () => {
    const store = await openStore(savedLibrary());
    store.updateElements(["s1"], (element) => (element.kind === "ship" ? { ...element, x: 12, y: 14 } : element));
    expect(store.elementById("r1")).toMatchObject({ points: [[12, 14], [20, 20]] });
  });

  it("selects what it adds and forgets the selection of what it removes", async () => {
    const store = await openStore(savedLibrary());
    store.addElements([shipAt("s7", 3, 3), shipAt("s8", 4, 4)]);
    expect(store.selected.map((element) => element.id)).toEqual(["s7", "s8"]);
    store.removeElements(["s7"]);
    expect(store.ui.selection).toEqual(["s8"]);
    expect(store.elementById("s7")).toBeNull();
  });

  it("opens a plan on the page asked for or its first page", async () => {
    const store = await openStore(savedLibrary());
    store.openPlan("plan-b");
    expect(store.page?.id).toBe("page-b1");
    store.openPlan("plan-b", "page-b2");
    expect(store.page?.id).toBe("page-b2");
  });

  it("reads the map and mode of the open plan from the catalog", async () => {
    const store = await openStore(savedLibrary());
    expect(store.currentMap?.name).toBe("Crash Zone Alpha");
    expect(store.currentMode).toMatchObject({ id: "cvc_domination", caps: [expect.objectContaining({ letter: "A" })] });
  });
});

describe("saving", () => {
  it("saves once, 600 ms after the last change, and reports it", async () => {
    const store = await openStore(savedLibrary());
    store.change(renamed("First"));
    expect(store.saveState).toBe("saving");
    await vi.advanceTimersByTimeAsync(500);
    store.change(renamed("Second"));
    await vi.advanceTimersByTimeAsync(599);
    expect(saves()).toEqual([]);
    await vi.advanceTimersByTimeAsync(1);
    expect(saves().map((library) => library.groups[0]?.name)).toEqual(["Second"]);
    expect(store.saveState).toBe("saved");
  });

  it("keeps a reloaded library from being overwritten by a save that was still waiting", async () => {
    const store = await openStore(savedLibrary());
    store.change(renamed("Pending"));
    answer({ ...savedLibrary(), version: 9 });
    await store.load();
    await vi.advanceTimersByTimeAsync(5000);
    await store.flush();
    expect(saves()).toEqual([]);
    expect(store.saveState).toBe("idle");
  });

  it("reports a failed save and succeeds when asked to try again", async () => {
    const store = await openStore(savedLibrary());
    answer(savedLibrary(), async () => {
      throw "Disk full";
    });
    store.change(renamed("Lost"));
    await vi.advanceTimersByTimeAsync(600);
    expect(store.saveState).toBe("failed");
    answer(savedLibrary());
    await store.flush();
    expect(store.saveState).toBe("saved");
    expect(saves().at(-1)?.groups[0]?.name).toBe("Lost");
  });
});
