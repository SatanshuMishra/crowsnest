import { describe, expect, it } from "vitest";
import { base64FromBytes, exportCaption, imageFileName, leftOutSelector } from "./image";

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
