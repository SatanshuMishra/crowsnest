import { beforeEach, describe, expect, it, vi } from "vitest";
import { imageHref, loadMapArt, mapImage } from "./map-art";

const backend = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: backend.invoke }));

interface ImageArgs {
  mapId: string;
  layer: string;
}

function serve(images: Record<string, string | Error>): void {
  backend.invoke.mockImplementation(async (_command: string, args: ImageArgs) => {
    const image = images[`${args.mapId}:${args.layer}`] ?? new Error("missing");
    if (image instanceof Error) throw image;
    return image;
  });
}

beforeEach(() => {
  backend.invoke.mockReset();
});

describe("imageHref", () => {
  it("wraps raw PNG data in a data URL and passes real addresses through", () => {
    expect(imageHref("iVBORw0KGgo")).toBe("data:image/png;base64,iVBORw0KGgo");
    expect(imageHref("https://example.test/map.png")).toBe("https://example.test/map.png");
    expect(imageHref("asset://localhost/maps/water.png")).toBe("asset://localhost/maps/water.png");
    expect(imageHref("   ")).toBeNull();
  });
});

describe("mapImage", () => {
  it("asks the backend once per map layer and asks again after a failure", async () => {
    serve({ "41_Cache:water": new Error("not yet") });
    expect(await mapImage("41_Cache", "water")).toBeNull();
    serve({ "41_Cache:water": "abc" });
    expect(await mapImage("41_Cache", "water")).toBe("data:image/png;base64,abc");
    expect(await mapImage("41_Cache", "water")).toBe("data:image/png;base64,abc");
    expect(backend.invoke).toHaveBeenCalledTimes(2);
  });
});

describe("loadMapArt", () => {
  it("reports the map picture as failed only when no layer loads", async () => {
    serve({ "42_Half:land": "land" });
    expect(await loadMapArt("42_Half")).toEqual({ mapId: "42_Half", images: ["data:image/png;base64,land"], failed: false });
    serve({});
    expect(await loadMapArt("43_None")).toEqual({ mapId: "43_None", images: [], failed: true });
  });
});
