import { describe, expect, it } from "vitest";
import { BEAD, OUTER, captionAbove, clampCentre, hoverAt, itemAngles, ringPositions, wedgeSpan } from "./radial";

const screen = { width: 1280, height: 760 };

describe("itemAngles", () => {
  it("puts two items left and right and three items top, lower right and lower left", () => {
    expect(itemAngles(2)).toEqual([180, 0]);
    expect(itemAngles(3)).toEqual([-90, 30, 150]);
  });

  it("starts any other count at the top and goes round clockwise in equal steps", () => {
    expect(itemAngles(8)).toEqual([-90, -45, 0, 45, 90, 135, 180, 225]);
    expect(wedgeSpan(8)).toBe(45);
  });
});

describe("hoverAt", () => {
  const centre: [number, number] = [400, 300];

  it("reads the hub within twenty pixels of the centre", () => {
    expect(hoverAt(centre, 8, [410, 310])).toEqual({ kind: "hub", distance: Math.hypot(10, 10) });
  });

  it("picks the wedge whose middle is nearest the pointer angle", () => {
    expect(hoverAt(centre, 8, [400, 220])).toMatchObject({ kind: "item", index: 0 });
    expect(hoverAt(centre, 8, [480, 300])).toMatchObject({ kind: "item", index: 2 });
    expect(hoverAt(centre, 2, [330, 290])).toMatchObject({ kind: "item", index: 0 });
  });

  it("keeps reading a wedge seventy pixels past the ring for a flick, and nothing beyond", () => {
    expect(hoverAt(centre, 8, [400, 300 - (OUTER + 70)])).toMatchObject({ kind: "item", index: 0 });
    expect(hoverAt(centre, 8, [400, 300 - (OUTER + 71)])).toBeNull();
  });
});

describe("clampCentre", () => {
  it("keeps the ring twelve pixels from every edge, with room for the caption below", () => {
    expect(clampCentre([5, 5], screen)).toEqual([OUTER + 12, OUTER + 12]);
    expect(clampCentre([1279, 759], screen)).toEqual([1280 - OUTER - 12, 760 - OUTER - 12 - 22]);
    expect(clampCentre([640, 380], screen)).toEqual([640, 380]);
  });
});

describe("ringPositions", () => {
  it("leaves the open ring where it is and moves its parent back along the trail as a bead", () => {
    const positions = ringPositions(
      [
        { centre: [400, 300], from: null },
        { centre: [600, 300], from: [480, 300] },
      ],
      screen,
    );
    expect(positions[1]).toEqual([600, 300]);
    expect(positions[0]).toEqual([600 - (OUTER + BEAD + 16), 300]);
  });

  it("strings older beads one bead apart behind the newest", () => {
    const positions = ringPositions(
      [
        { centre: [300, 400], from: null },
        { centre: [500, 400], from: [380, 400] },
        { centre: [500, 200], from: [500, 320] },
      ],
      screen,
    );
    expect(positions[1]).toEqual([500, 200 + OUTER + BEAD + 16]);
    expect(positions[0]).toEqual([500 - (BEAD * 2 + 16), 200 + OUTER + BEAD + 16]);
  });
});

describe("captionAbove", () => {
  it("moves the caption above the ring when the trail runs below it or the ring sits low", () => {
    expect(captionAbove([[640, 300]], screen)).toBe(false);
    expect(captionAbove([[640, 700]], screen)).toBe(true);
    expect(captionAbove([[640, 500], [640, 300]], screen)).toBe(true);
  });
});
