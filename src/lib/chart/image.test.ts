import { describe, expect, it } from "vitest";
import {
  base64FromBytes,
  ELLIPSIS,
  exportCaption,
  fitText,
  FOOTER_HEIGHT,
  imageFileName,
  leftOutSelector,
  planPages,
  SHEET_GAP,
  SHEET_TILE,
  sheetLayout,
  zipFileName,
} from "./image";
import type { Library, Plan } from "./types";

describe("imageFileName", () => {
  it("names the picture after the plan and page without characters Windows refuses in a file name", () => {
    const backslash = String.fromCharCode(92);
    expect(imageFileName(`Clan: A${backslash}B/C`, 'Push "late"? <1|2>*')).toBe("Clan ABC - Push late 12.png");
  });
});

describe("exportCaption", () => {
  it("puts the page, its clock, the map and the layout under the picture", () => {
    expect(exportCaption({ name: "Push", clock: "18:30" }, { name: "Test Bay" }, { label: "Clan battle" })).toBe(
      "Push · 18:30 · Test Bay · Clan battle",
    );
  });
});

describe("base64FromBytes", () => {
  it("encodes a picture larger than one chunk the same as a whole-buffer encoder", () => {
    const bytes = Uint8Array.from({ length: 70_001 }, (_, index) => (index * 31) % 256);
    expect(base64FromBytes(bytes)).toBe(Buffer.from(bytes).toString("base64"));
  });
});

describe("leftOutSelector", () => {
  it("leaves the map art, selection, drafts and laser out of every picture and the ink out on request", () => {
    expect(leftOutSelector(true)).not.toContain('"ink"');
    expect(leftOutSelector(true)).toContain('[data-layer="selection"]');
    expect(leftOutSelector(false)).toContain('[data-layer="ink"]');
  });
});

describe("pictures of several plans", () => {
  const plan = (id: string, name: string, pageIds: string[]): Plan => ({
    id,
    name,
    mapId: "40_Test",
    modeId: "cvc_domination",
    team: 0,
    pageIds,
    updatedAt: 1,
  });
  const page = (id: string, name: string) => ({ id, name, clock: "20:00", elements: [], ink: [] });
  const library: Library = {
    version: 1,
    groups: [],
    plans: { a: plan("a", "North", ["p1", "p2"]), b: plan("b", "North", ["p3", "gone"]), c: plan("c", "Cap rush", ["p4"]) },
    pages: { p1: page("p1", "Spawn"), p2: page("p2", "Push"), p3: page("p3", "Spawn"), p4: page("p4", "Spawn") },
  };

  it("lists every page of each picked plan in order, numbered, with no two files sharing a name", () => {
    expect(planPages(library, ["c", "a", "b", "missing"])).toEqual([
      { planId: "c", pageId: "p4", fileName: "Cap rush - 1 Spawn.png" },
      { planId: "a", pageId: "p1", fileName: "North - 1 Spawn.png" },
      { planId: "a", pageId: "p2", fileName: "North - 2 Push.png" },
      { planId: "b", pageId: "p3", fileName: "North - 1 Spawn (2).png" },
    ]);
  });

  it("tiles pages in a near-square grid with a gap around and between them", () => {
    const tall = SHEET_TILE + FOOTER_HEIGHT;
    const five = sheetLayout(5);
    expect(five.width).toBe(3 * SHEET_TILE + 4 * SHEET_GAP);
    expect(five.height).toBe(2 * tall + 3 * SHEET_GAP);
    expect(five.spots[0]).toEqual([SHEET_GAP, SHEET_GAP]);
    expect(five.spots[3]).toEqual([SHEET_GAP, 2 * SHEET_GAP + tall]);
    expect(five.spots[4]).toEqual([2 * SHEET_GAP + SHEET_TILE, 2 * SHEET_GAP + tall]);
    expect(sheetLayout(1).spots).toEqual([[SHEET_GAP, SHEET_GAP]]);
  });

  it("names the ZIP after how many plans it holds", () => {
    expect(zipFileName(1)).toBe("Crowsnest - 1 plan.zip");
    expect(zipFileName(7)).toBe("Crowsnest - 7 plans.zip");
  });
});

describe("fitText", () => {
  const measure = (value: string): number => Array.from(value).length * 10;

  it("leaves a footer line that fits as it is", () => {
    expect(fitText("Cap rush", 80, measure)).toBe("Cap rush");
  });

  it("cuts a long plan name to the space beside the caption and ends it with an ellipsis", () => {
    const name = fitText("Late push through the northern islands", 120, measure);
    expect(name).toBe(`Late push t${ELLIPSIS}`);
    expect(measure(name)).toBeLessThanOrEqual(120);
  });

  it("keeps a single letter when that is all that fits, and nothing when not even the ellipsis does", () => {
    expect(fitText("Cap rush", 25, measure)).toBe(`C${ELLIPSIS}`);
    expect(fitText("Cap rush", 5, measure)).toBe("");
  });
});
