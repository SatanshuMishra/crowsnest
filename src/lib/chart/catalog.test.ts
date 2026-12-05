import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  availableRanges,
  ChartCatalogStore,
  CONCEALED_BUILD,
  FREE_MODE,
  GAME_MODES,
  indexCatalog,
  mapById,
  modeLabel,
  modeOf,
  modesOf,
  nationName,
  rangeValue,
  roman,
  searchShips,
  seenModeCount,
  sideOfTeam,
  speedOf,
  startSide,
  statsFor,
  teamAnchors,
  torpedoChoice,
  withLayouts,
} from "./catalog.svelte";
import type { ChartCap, ChartCatalog, ChartLayout, ChartShip } from "./types";

const backend = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: backend.invoke }));

const cap = (letter: string, x: number, y: number, team: number, base = false): ChartCap => ({
  letter,
  x,
  y,
  r: 3,
  base,
  team,
});

function ship(id: string, name: string, tier: number, patch: Partial<ChartShip> = {}): ChartShip {
  return {
    id,
    name,
    tier,
    cls: "dd",
    nation: "Europe",
    conceal: 6,
    air: 2.5,
    speed: 38,
    main: 11,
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

const layouts: ChartLayout[] = [
  { mapId: "52_Britain", modeId: "cvc_domination", caps: [cap("A", 8, 24, -1), cap("B", 17, 33, -1)] },
  { mapId: "52_Britain", modeId: "domination_3point", caps: [cap("A", 10, 10, 0), cap("C", 32, 32, 1)] },
];

const catalog: ChartCatalog = {
  build: 9876,
  state: "ready",
  maps: [
    { id: "52_Britain", name: "Crash Zone Alpha", imageKm: 42, km: 42 },
    { id: "04_Archipelago", name: "Archipelago", imageKm: 30, km: 30 },
    { id: "00_Port", name: "Port", imageKm: 10, km: 0 },
  ],
  layouts,
  ships: [
    ship("PWSD110", "Småland", 10),
    ship("PJSD012", "Shimakaze", 10),
    ship("PRSD210", "Grozovoy", 10),
    ship("PJSD008", "Kagero", 8),
    ship("PASB018", "Montana", 10, { cls: "bb", conceal: 16.5, torp: [], speed: null, main: 23.6, radar: null }),
    ship("PASC020", "Des Moines", 10, { cls: "ca", conceal: 12.9, torp: [], radar: 9.9, main: 17.4 }),
    ship("PASD005", "Wickes", 5),
  ],
};

const index = indexCatalog(catalog);
const britain = { id: "52_Britain" };

describe("maps and modes", () => {
  it("lists maps with a playable area, sorted by name", () => {
    expect(index.maps.map((map) => map.name)).toEqual(["Archipelago", "Crash Zone Alpha"]);
  });

  it("falls back to the first map for an unknown id and to nothing without maps", () => {
    expect(mapById(index, "52_Britain")?.name).toBe("Crash Zone Alpha");
    expect(mapById(index, "99_Nowhere")?.name).toBe("Archipelago");
    expect(mapById(indexCatalog({ build: null, maps: [], layouts: [], ships: [] }), "52_Britain")).toBeNull();
  });

  it("lists every game mode in order, marks the unseen ones and ends with the map alone", () => {
    const modes = modesOf(index, britain);
    expect(modes.map((mode) => mode.id)).toEqual([...GAME_MODES.map((mode) => mode.id), "free"]);
    expect(modes.find((mode) => mode.id === "cvc_domination")).toMatchObject({ unseen: false, caps: layouts[0]?.caps });
    expect(modes.find((mode) => mode.id === "armsrace")).toMatchObject({ unseen: true, caps: [] });
    expect(modes.at(-1)).toEqual(FREE_MODE);
    expect(seenModeCount(index, britain)).toBe(2);
  });

  it("adds the occasional and unnamed modes a map has after the everyday ones", () => {
    const extra = withLayouts(index, [
      { mapId: "52_Britain", modeId: "domination_tournament_3point", caps: [cap("A", 5, 5, -1)] },
      { mapId: "52_Britain", modeId: "ranked_domination", caps: [cap("B", 6, 6, -1)] },
      { mapId: "52_Britain", modeId: "zz_event_rush", caps: [cap("C", 7, 7, -1)] },
    ]);
    const tail = modesOf(extra, britain).slice(GAME_MODES.length);
    expect(tail.map((mode) => [mode.id, mode.label])).toEqual([
      ["ranked_domination", "Ranked battle"],
      ["domination_tournament_3point", "Tournament"],
      ["zz_event_rush", "Zz event rush"],
      ["free", "Map only"],
    ]);
    expect(seenModeCount(extra, britain)).toBe(3);
    expect(modesOf(extra, { id: "04_Archipelago" }).map((mode) => mode.id)).toEqual([
      ...GAME_MODES.map((mode) => mode.id),
      "free",
    ]);
  });

  it("names an unknown mode from its id", () => {
    expect(modeLabel("domination_5point_storm")).toBe("Domination 5point storm");
  });

  it("prefers the asked mode, then the first seen mode, then the map alone", () => {
    expect(modeOf(index, britain, "cvc_domination").id).toBe("cvc_domination");
    expect(modeOf(index, britain, "armsrace")).toMatchObject({ id: "armsrace", unseen: true });
    expect(modeOf(index, britain, "unknown").id).toBe("domination_3point");
    expect(modeOf(index, { id: "04_Archipelago" }, "unknown")).toEqual(FREE_MODE);
  });

  it("replaces the modes when fresh layouts arrive", () => {
    const refreshed = withLayouts(index, [{ mapId: "04_Archipelago", modeId: "armsrace", caps: [cap("A", 5, 5, -1)] }]);
    expect(seenModeCount(refreshed, { id: "04_Archipelago" })).toBe(1);
    expect(seenModeCount(refreshed, britain)).toBe(0);
  });
});

describe("ships", () => {
  const names = (list: ChartShip[]) => list.map((entry) => entry.name);

  it("finds ships whatever the accents, names that start with the query first", () => {
    expect(names(searchShips(index, "smaland"))).toEqual(["Småland"]);
    expect(names(searchShips(index, "ka"))).toEqual(["Kagero", "Shimakaze"]);
  });

  it("lists ships from the minimum tier up when nothing is typed and honours the class filter and limit", () => {
    expect(names(searchShips(index, "", { minTier: 10, cls: "dd" }))).toEqual(["Grozovoy", "Shimakaze", "Småland"]);
    expect(searchShips(index, "", { minTier: 1, limit: 2 })).toHaveLength(2);
    expect(names(searchShips(index, "", { minTier: 8 }))).not.toContain("Wickes");
  });

  it("uses class defaults for a ship with no hull chosen", () => {
    expect(statsFor(index, { shipId: null, cls: "bb" })).toMatchObject({ name: null, conceal: 17, main: 22, torp: [] });
    expect(statsFor(index, { shipId: "PASC020", cls: "ca" })).toMatchObject({ name: "Des Moines", radar: 9.9 });
  });

  it("shrinks detection ranges for the concealment build and rounds to ten metres", () => {
    const desMoines = { shipId: "PASC020", cls: "ca" as const };
    expect(rangeValue(index, { ...desMoines, build: "stock" }, "detect")).toBe(12.9);
    expect(rangeValue(index, { ...desMoines, build: "concealed" }, "detect")).toBe(Math.round(12.9 * CONCEALED_BUILD * 100) / 100);
    expect(rangeValue(index, { ...desMoines, build: "concealed" }, "radar")).toBe(9.9);
  });

  it("reads the longest torpedo unless another is chosen, and has no range for gear the ship lacks", () => {
    const smaland = { shipId: "PWSD110", cls: "dd" as const, build: "stock" as const };
    expect(rangeValue(index, smaland, "torp")).toBe(12);
    expect(rangeValue(index, { ...smaland, torpIndex: 0 }, "torp")).toBe(8);
    expect(rangeValue(index, { ...smaland, torpIndex: 7 }, "torp")).toBe(12);
    expect(torpedoChoice([8, 12], -3)).toBe(0);
    expect(torpedoChoice([], undefined)).toBe(0);
    expect(rangeValue(index, smaland, "radar")).toBeNull();
    expect(availableRanges(index, smaland).map((kind) => kind.id)).toEqual(["detect", "air", "main", "torp"]);
  });

  it("knows the speed of a ship and falls back to the class or a standard speed", () => {
    expect(speedOf(index, { shipId: "PJSD012", cls: "dd" })).toBe(38);
    expect(speedOf(index, { shipId: null, cls: "bb" })).toBe(30);
    expect(speedOf(index, { shipId: "PASB018", cls: "bb" })).toBe(33);
  });

  it("writes tiers as Roman numerals and nations by their usual names", () => {
    expect(roman(10)).toBe("X");
    expect(roman(11)).toBe("★");
    expect(nationName("USA")).toBe("U.S.A.");
    expect(nationName("Pan_Asia")).toBe("Pan-Asia");
    expect(nationName("Europe")).toBe("Europe");
    expect(nationName("Commonwealth_Navy")).toBe("Commonwealth Navy");
  });
});

describe("team anchors", () => {
  const mode = { caps: [cap("A", 10, 4, 0), cap("B", 14, 4, 0), cap("C", 20, 20, -1)] };

  it("centres each team on its own caps and ignores neutral ones", () => {
    expect(teamAnchors(mode)).toEqual({ 0: [12, 4] });
  });

  it("names the side a team starts on, mirroring the other team when it has no caps", () => {
    const map = { imageKm: 24 };
    expect(startSide(map, mode, 0)).toBe("north");
    expect(startSide(map, mode, 1)).toBe("south");
    expect(startSide(map, { caps: [] }, 0)).toBeNull();
  });

  it("colours caps by the planning team", () => {
    expect(sideOfTeam(0, 0)).toBe("ally");
    expect(sideOfTeam(1, 0)).toBe("enemy");
    expect(sideOfTeam(-1, 0)).toBe("neutral");
  });
});

describe("ChartCatalogStore", () => {
  beforeEach(() => {
    backend.invoke.mockReset();
  });

  it("loads the catalog and reports the state the game install gave", async () => {
    backend.invoke.mockResolvedValueOnce({ ...catalog, state: "noInstall" });
    const store = new ChartCatalogStore();
    expect(store.state).toBe("loading");
    await store.load();
    expect(backend.invoke).toHaveBeenCalledWith("chart_catalog");
    expect(store.state).toBe("noInstall");
    expect(store.maps.map((map) => map.id)).toEqual(["04_Archipelago", "52_Britain"]);
    expect(store.shipById("PJSD012")?.name).toBe("Shimakaze");
  });

  it("reports a failure with the message from the backend", async () => {
    backend.invoke.mockRejectedValueOnce("The game folder moved.");
    const store = new ChartCatalogStore();
    await store.load();
    expect(store.state).toBe("failed");
    expect(store.error).toBe("The game folder moved.");
    expect(store.maps).toEqual([]);
  });

  it("refreshes layouts without reloading ships", async () => {
    backend.invoke.mockResolvedValueOnce(catalog);
    const store = new ChartCatalogStore();
    await store.load();
    backend.invoke.mockResolvedValueOnce([{ mapId: "04_Archipelago", modeId: "armsrace", caps: [] }]);
    expect(await store.refreshLayouts()).toBe(true);
    expect(backend.invoke).toHaveBeenLastCalledWith("chart_refresh_layouts");
    expect(store.seenModeCount({ id: "04_Archipelago" })).toBe(1);
    expect(store.ships).toHaveLength(catalog.ships.length);
  });

  it("keeps the layouts it had when a refresh fails", async () => {
    backend.invoke.mockResolvedValueOnce(catalog);
    const store = new ChartCatalogStore();
    await store.load();
    backend.invoke.mockRejectedValueOnce("Replays unreadable");
    expect(await store.refreshLayouts()).toBe(false);
    expect(store.seenModeCount(britain)).toBe(2);
    expect(store.refreshing).toBe(false);
  });
});
