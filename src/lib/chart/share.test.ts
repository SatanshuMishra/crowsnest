import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ChartCatalogStore } from "./catalog.svelte";
import {
  importPayload,
  MAX_CODE_LENGTH,
  MAX_MARK_POINTS,
  MAX_PAGE_ELEMENTS,
  MAX_PAYLOAD_BYTES,
  MAX_SHARED_PLANS,
  readShareCode,
  readShareCodes,
  SHARE_MESSAGES,
  SHARE_PREFIX,
  shareCode,
  ShareCodeError,
  shareCodes,
  type SharePayload,
} from "./share";
import { ChartStore } from "./store.svelte";
import type { ChartCatalog, InkStroke, Library, PlanElement, RouteElement, ShipElement } from "./types";

const backend = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: backend.invoke }));

const catalogData: ChartCatalog = {
  build: 1,
  state: "ready",
  maps: [{ id: "40_Test", name: "Test Bay", imageKm: 40, km: 40 }],
  layouts: [{ mapId: "40_Test", modeId: "cvc_domination", caps: [] }],
  ships: [],
};

const ship: ShipElement = {
  id: "s1",
  kind: "ship",
  side: "ally",
  cls: "dd",
  shipId: null,
  label: "Scout",
  heading: 90,
  x: 10.123456,
  y: 12,
  rings: ["detect"],
  build: "concealed",
  state: "active",
};

const route: RouteElement = {
  id: "r1",
  kind: "route",
  points: [[3, 3], [15, 15]],
  color: "ally",
  width: 2,
  dash: "solid",
  head: "end",
  shipId: "s1",
};

const stroke: InkStroke = { id: "i1", points: [[1, 1], [2, 2]], color: "laser", width: 3 };

function library(): Library {
  return {
    version: 1,
    groups: [{ id: "g1", name: "Plans", collapsed: true, planIds: ["plan-a"] }],
    plans: {
      "plan-a": {
        id: "plan-a",
        name: "North push",
        mapId: "40_Test",
        modeId: "cvc_domination",
        team: 1,
        pageIds: ["p1", "p2"],
        updatedAt: 1,
      },
    },
    pages: {
      p1: { id: "p1", name: "Spawn", clock: "20:00", notes: "Smoke early", elements: [ship], ink: [stroke] },
      p2: { id: "p2", name: "Push", clock: "18:30", elements: [], ink: [] },
    },
  };
}

function payload(patch: Partial<SharePayload> = {}): SharePayload {
  return {
    v: 1,
    plan: { name: "Shared push", mapId: "99_Gone", modeId: "cvc_domination", team: 1 },
    pages: [{ name: "Spawn", clock: "20:00", elements: [ship, route], ink: [] }],
    ...patch,
  };
}

async function deflated(text: string): Promise<Uint8Array> {
  const stream = new Blob([text]).stream().pipeThrough(new CompressionStream("deflate-raw"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

async function codeOf(value: unknown): Promise<string> {
  const bytes = await deflated(JSON.stringify(value));
  const binary = Array.from(bytes, (byte) => String.fromCharCode(byte)).join("");
  return SHARE_PREFIX + btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

async function rejection(code: string): Promise<unknown> {
  return readShareCode(code).then(
    () => null,
    (error: unknown) => error,
  );
}

describe("share codes", () => {
  it("carries a plan and its pages from one player to another", async () => {
    const code = await shareCode(library(), "plan-a");
    expect(code.startsWith("CRN1.")).toBe(true);
    const read = await readShareCode(code);
    expect(read.plan).toEqual({ name: "North push", mapId: "40_Test", modeId: "cvc_domination", team: 1 });
    expect(read.pages.map((page) => [page.name, page.clock, page.notes])).toEqual([
      ["Spawn", "20:00", "Smoke early"],
      ["Push", "18:30", undefined],
    ]);
    expect(read.pages[0]?.elements).toEqual([{ ...ship, x: 10.123 }]);
    expect(read.pages[0]?.ink).toEqual([stroke]);
  });

  it("leaves the ink behind when asked", async () => {
    const read = await readShareCode(await shareCode(library(), "plan-a", { ink: false }));
    expect(read.pages[0]?.ink).toEqual([]);
  });

  it("reads a code that picked up spaces and line breaks on the way", async () => {
    const code = await shareCode(library(), "plan-a");
    const lineBreak = String.fromCharCode(13, 10);
    const broken = ["  ", code.slice(0, 20), lineBreak, code.slice(20, 40), " ", code.slice(40), lineBreak].join("");
    expect((await readShareCode(broken)).plan.name).toBe("North push");
  });

  it("refuses to share a plan that is gone", async () => {
    await expect(shareCode(library(), "plan-z")).rejects.toThrow(SHARE_MESSAGES.missingPlan);
  });
});

function twoPlans(): Library {
  const base = library();
  const second = { ...base.plans["plan-a"]!, id: "plan-b", name: "South hold", pageIds: ["p2"] };
  return { ...base, plans: { ...base.plans, "plan-b": second } };
}

describe("codes for several plans", () => {
  it("puts one code per plan on its own line and reads them all back in order", async () => {
    const text = await shareCodes(twoPlans(), ["plan-b", "plan-a"]);
    expect(text.split("\n")).toHaveLength(2);
    const read = await readShareCodes(text);
    expect(read.map((entry) => entry.plan.name)).toEqual(["South hold", "North push"]);
  });

  it("splits codes that a chat ran together or wrapped across lines", async () => {
    const [first, second] = (await shareCodes(twoPlans(), ["plan-a", "plan-b"])).split("\n");
    const wrapped = `${first!.slice(0, 30)}\r\n${first!.slice(30)}${second}`;
    expect((await readShareCodes(wrapped)).map((entry) => entry.plan.name)).toEqual(["North push", "South hold"]);
  });

  it("reads a single code the same way readShareCode does", async () => {
    const read = await readShareCodes(await shareCode(library(), "plan-a"));
    expect(read.map((entry) => entry.plan.name)).toEqual(["North push"]);
  });

  it("exports as many plans at once as one paste opens, and refuses one more", async () => {
    const base = library();
    const ids = Array.from({ length: MAX_SHARED_PLANS + 1 }, (_, index) => `plan-${index}`);
    const plans = Object.fromEntries(ids.map((id) => [id, { ...base.plans["plan-a"]!, id, name: id }]));
    const many = { ...base, plans };
    const text = await shareCodes(many, ids.slice(0, MAX_SHARED_PLANS));
    expect(await readShareCodes(text)).toHaveLength(MAX_SHARED_PLANS);
    await expect(shareCodes(many, ids)).rejects.toThrow(SHARE_MESSAGES.tooMany);
  });

  it("refuses text that is not codes, and more codes than one paste should hold", async () => {
    await expect(readShareCodes("hello CRN1.abc")).rejects.toThrow(SHARE_MESSAGES.notCode);
    const code = await shareCode(library(), "plan-a");
    await expect(readShareCodes(code.repeat(MAX_SHARED_PLANS + 1))).rejects.toThrow(SHARE_MESSAGES.tooMany);
  });
});

describe("rejecting codes", () => {
  it("explains text that is not a plan code", async () => {
    expect(await rejection("let us push B")).toEqual(new ShareCodeError(SHARE_MESSAGES.notCode));
  });

  it("asks for an update when the code comes from a newer version", async () => {
    expect(await rejection("CRN2.abcdef")).toEqual(new ShareCodeError(SHARE_MESSAGES.newer));
  });

  it("calls a code with stray characters or no compressed plan damaged", async () => {
    expect(await rejection("CRN1.abc$def")).toEqual(new ShareCodeError(SHARE_MESSAGES.damaged));
    expect(await rejection("CRN1.QUJD")).toEqual(new ShareCodeError(SHARE_MESSAGES.damaged));
    const valid = await codeOf(payload());
    expect(await rejection(valid.slice(0, -6))).toEqual(new ShareCodeError(SHARE_MESSAGES.damaged));
  });

  it("finds no plan in a code with no pages or a broken element", async () => {
    expect(await rejection(await codeOf(payload({ pages: [] })))).toEqual(new ShareCodeError(SHARE_MESSAGES.noPlan));
    const broken = { ...payload(), pages: [{ name: "Spawn", clock: "20:00", elements: [{ kind: "ship" }], ink: [] }] };
    expect(await rejection(await codeOf(broken))).toEqual(new ShareCodeError(SHARE_MESSAGES.noPlan));
    expect(await rejection(await codeOf({ ...payload(), v: 2 }))).toEqual(new ShareCodeError(SHARE_MESSAGES.noPlan));
  });

  it("refuses a code whose page holds more marks or points than a plan needs", async () => {
    const crowd = Array.from({ length: MAX_PAGE_ELEMENTS + 1 }, (_, index) => ({ ...ship, id: `s${index}` }));
    const crowded = payload({ pages: [{ name: "Spawn", clock: "20:00", elements: crowd, ink: [] }] });
    expect(await rejection(await codeOf(crowded))).toEqual(new ShareCodeError(SHARE_MESSAGES.tooLarge));
    const long: RouteElement = { ...route, points: Array.from({ length: MAX_MARK_POINTS + 1 }, (_, index) => [index % 40, 1]) };
    const winding = payload({ pages: [{ name: "Spawn", clock: "20:00", elements: [long], ink: [] }] });
    expect(await rejection(await codeOf(winding))).toEqual(new ShareCodeError(SHARE_MESSAGES.tooLarge));
  });

  it("refuses a code that is too long to paste or unpacks to too much", async () => {
    expect(await rejection(SHARE_PREFIX + "a".repeat(MAX_CODE_LENGTH))).toEqual(new ShareCodeError(SHARE_MESSAGES.tooLarge));
    const bomb = await codeOf({ ...payload(), padding: " ".repeat(MAX_PAYLOAD_BYTES) });
    expect(bomb.length).toBeLessThan(MAX_CODE_LENGTH);
    expect(await rejection(bomb)).toEqual(new ShareCodeError(SHARE_MESSAGES.tooLarge));
  });
});

describe("importPayload", () => {
  beforeEach(() => {
    backend.invoke.mockReset();
    backend.invoke.mockImplementation(async (command: string) => {
      if (command === "chart_catalog") return catalogData;
      if (command === "chart_library") return library();
      return undefined;
    });
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  async function openStore(): Promise<ChartStore> {
    const catalog = new ChartCatalogStore();
    await catalog.load();
    const store = new ChartStore({ catalog, storage: null });
    await store.load();
    return store;
  }

  it("files the plan first in the group, opens it and keeps a route on its ship", async () => {
    const store = await openStore();
    const planId = importPayload(payload(), "g1", store);
    expect(store.plan).toMatchObject({ id: planId, name: "Shared push", team: 1 });
    expect(store.library.groups[0]).toMatchObject({ collapsed: false, planIds: [planId, "plan-a"] });
    expect(store.page?.name).toBe("Spawn");
    const placed = store.elements;
    const importedShip = placed.find((element) => element.kind === "ship");
    expect(placed.find((element) => element.kind === "route")).toMatchObject({
      shipId: importedShip?.id,
      points: [[10.123456, 12], [15, 15]],
    });
  });

  it("gives every imported mark a fresh id, so repeated ids in a code cannot break the board", async () => {
    const store = await openStore();
    const twin: ShipElement = { ...ship, label: "Twin", rings: ["detect", "detect", "air"] };
    importPayload(payload({ pages: [{ name: "Spawn", clock: "20:00", elements: [ship, twin], ink: [stroke, stroke] }] }), null, store);
    const ids = [...store.elements.map((element) => element.id), ...(store.page?.ink ?? []).map((mark) => mark.id)];
    expect(new Set(ids).size).toBe(4);
    expect(ids).not.toContain("s1");
    expect(store.elements.find((element) => element.kind === "ship" && element.label === "Twin")).toMatchObject({
      rings: ["detect", "air"],
    });
  });

  it("keeps only the fields a mark is known to have", async () => {
    const store = await openStore();
    const padded = { ...ship, pad: "x".repeat(1000) } as PlanElement;
    importPayload(payload({ pages: [{ name: "Spawn", clock: "20:00", elements: [padded], ink: [{ ...stroke, pad: 1 } as InkStroke] }] }), null, store);
    expect(Object.keys(store.elements[0] ?? {})).not.toContain("pad");
    expect(Object.keys(store.page?.ink[0] ?? {})).not.toContain("pad");
  });

  it("puts a plan for a map this install lacks on the first map", async () => {
    const store = await openStore();
    importPayload(payload(), null, store);
    expect(store.plan).toMatchObject({ mapId: "40_Test", modeId: "cvc_domination" });
  });

  it("can be undone in one step", async () => {
    const store = await openStore();
    importPayload(payload(), null, store);
    store.undo();
    expect(Object.keys(store.library.plans)).toEqual(["plan-a"]);
    expect(store.plan?.id).toBe("plan-a");
  });
});
