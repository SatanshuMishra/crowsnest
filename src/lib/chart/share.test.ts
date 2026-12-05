import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ChartCatalogStore } from "./catalog.svelte";
import {
  importPayload,
  MAX_CODE_LENGTH,
  MAX_PAYLOAD_BYTES,
  readShareCode,
  SHARE_MESSAGES,
  SHARE_PREFIX,
  shareCode,
  ShareCodeError,
  type SharePayload,
} from "./share";
import { ChartStore } from "./store.svelte";
import type { ChartCatalog, InkStroke, Library, RouteElement, ShipElement } from "./types";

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
    expect(store.elementById("r1")).toMatchObject({ points: [[10.123456, 12], [15, 15]] });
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
