import { beforeEach, describe, expect, it, vi } from "vitest";
import { ColumnChoice } from "./columnChoice.svelte";
import { PRESETS } from "./columns";
import { app } from "./state.svelte";
import type { ColumnSort, Settings } from "./types";

const backend = vi.hoisted(() => ({
  saveSettings: vi.fn(),
  onSnapshot: async () => () => undefined,
  onShipLog: async () => () => undefined,
  snapshot: async () => null,
  settings: vi.fn(),
  appInfo: async () => null,
  shipLog: async () => null,
}));

vi.mock("./backend", () => ({ backend }));

const OWN = ["ship.battles", "ship.spotting", "account.karma"];
const TEAMWORK = PRESETS.find((preset) => preset.id === "teamwork")?.columns ?? [];

async function choiceFrom(saved: Partial<Settings>): Promise<ColumnChoice> {
  backend.settings.mockResolvedValue({ columns: [], ownColumns: [], sort: null, ...saved });
  await app.start();
  return new ColumnChoice(() => app.settings as Settings);
}

beforeEach(() => {
  backend.saveSettings.mockReset().mockImplementation(async (settings: Settings) => settings);
});

describe("ColumnChoice", () => {
  it("shows a preset while it is tried on without saving it", async () => {
    const choice = await choiceFrom({ columns: OWN, ownColumns: OWN });
    choice.tryOut(TEAMWORK);
    expect(choice.shown.columns).toEqual(TEAMWORK);
    expect(choice.columns).toEqual(OWN);
    choice.tryOut(null);
    expect(choice.shown.columns).toEqual(OWN);
    expect(backend.saveSettings).not.toHaveBeenCalled();
  });

  it("keeps Your own when a preset is chosen, ready to go back to", async () => {
    const choice = await choiceFrom({});
    expect(choice.own).toBeNull();
    choice.apply(OWN);
    choice.apply([...TEAMWORK]);
    expect(choice.columns).toEqual(TEAMWORK);
    expect(choice.own).toEqual(OWN);
  });

  it("keeps the sort while its column is taken away, for when it comes back", async () => {
    const sort: ColumnSort = { column: "ship.damage", descending: true };
    const choice = await choiceFrom({ columns: ["ship.battles", "ship.damage"], sort });
    choice.apply(["ship.battles"]);
    expect(app.settings?.sort).toEqual(sort);
  });
});
