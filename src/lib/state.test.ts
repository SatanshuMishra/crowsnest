import { beforeEach, describe, expect, it, vi } from "vitest";
import { SettingsStore, app } from "./state.svelte";
import type { Settings, ShipLog } from "./types";

const backend = vi.hoisted(() => ({
  saveSettings: vi.fn(),
  onSnapshot: vi.fn(),
  onShipLog: vi.fn(),
  snapshot: vi.fn(),
  settings: vi.fn(),
  appInfo: vi.fn(),
  shipLog: vi.fn(),
}));

vi.mock("./backend", () => ({ backend }));

const initial: Settings = {
  installPath: null,
  replaysDirOverride: null,
  regionOverride: null,
  applicationId: null,
  theme: "system",
  density: "comfortable",
  textSize: "normal",
  palette: "muted",
  coloredValues: true,
  highlight: "edge",
  highlightStat: "personalRating",
  teamAverage: "mean",
  soloStats: false,
  showClanTags: true,
  columns: [],
  ownColumns: [],
  sort: null,
  alwaysOnTop: false,
  closeToTray: false,
  checkForUpdates: true,
  introSeen: 0,
  welcomePending: false,
};

const emptyLog: ShipLog = {
  state: { kind: "none" },
  count: { kind: "playing" },
  playerName: null,
  ship: null,
  mode: "random",
  expected: null,
  sheets: [],
};

interface SaveRequest {
  settings: Settings;
  resolve: (saved: Settings) => void;
  reject: (error: unknown) => void;
}

function mockedBackend() {
  const requests: SaveRequest[] = [];
  const save = vi.fn(
    (settings: Settings) =>
      new Promise<Settings>((resolve, reject) => {
        requests.push({ settings, resolve, reject });
      }),
  );
  const request = (index: number): Promise<SaveRequest> =>
    vi.waitFor(() => {
      const found = requests[index];
      if (!found) {
        throw new Error(`No save request ${index}`);
      }
      return found;
    });
  return { save, request };
}

function loadedStore(save: (settings: Settings) => Promise<Settings>): SettingsStore {
  const store = new SettingsStore(save);
  store.load(initial);
  return store;
}

describe("SettingsStore", () => {
  it("shows a change at once, then what the backend saved", async () => {
    const { save, request } = mockedBackend();
    const store = loadedStore(save);
    const saving = store.update({ applicationId: "ABC" });
    expect(store.current?.applicationId).toBe("ABC");
    (await request(0)).resolve({ ...initial, applicationId: "abc" });
    await expect(saving).resolves.toBe(true);
    expect(store.current?.applicationId).toBe("abc");
    expect(store.saveError).toBeNull();
  });

  it("rolls a failed change back to the last saved settings", async () => {
    const { save, request } = mockedBackend();
    const store = loadedStore(save);
    const dark = { ...initial, theme: "dark" } as const;
    const first = store.update({ theme: "dark" });
    (await request(0)).resolve(dark);
    await first;
    const second = store.update({ density: "compact" });
    (await request(1)).reject("disk full");
    await expect(second).resolves.toBe(false);
    expect(store.current).toEqual(dark);
    expect(store.saveError).toBe("disk full");
  });

  it("saves one change at a time, each with the changes before it", async () => {
    const { save, request } = mockedBackend();
    const store = loadedStore(save);
    const first = store.update({ theme: "dark" });
    const second = store.update({ density: "compact" });
    const opening = await request(0);
    expect(save).toHaveBeenCalledTimes(1);
    opening.resolve({ ...initial, theme: "dark" });
    await first;
    expect(store.current).toEqual({ ...initial, theme: "dark", density: "compact" });
    const closing = await request(1);
    expect(closing.settings).toEqual({ ...initial, theme: "dark", density: "compact" });
    closing.reject("disk full");
    await second;
    expect(store.current).toEqual({ ...initial, theme: "dark" });
    expect(store.saveError).toBe("disk full");
  });

  it("keeps quiet about a failed change once a later one saved it", async () => {
    const { save, request } = mockedBackend();
    const store = loadedStore(save);
    const first = store.update({ theme: "dark" });
    const second = store.update({ density: "compact" });
    const newest = { ...initial, theme: "dark", density: "compact" } as const;
    (await request(0)).reject("disk full");
    await expect(first).resolves.toBe(false);
    expect(store.current).toEqual(newest);
    (await request(1)).resolve(newest);
    await second;
    expect(store.current).toEqual(newest);
    expect(store.saveError).toBeNull();
  });

  it("clears the error once a later change is saved", async () => {
    const { save, request } = mockedBackend();
    const store = loadedStore(save);
    const failed = store.update({ theme: "dark" });
    (await request(0)).reject("disk full");
    await failed;
    const saved = store.update({ theme: "light" });
    (await request(1)).resolve({ ...initial, theme: "light" });
    await saved;
    expect(store.current?.theme).toBe("light");
    expect(store.saveError).toBeNull();
  });

  it("saves nothing before settings load", async () => {
    const { save } = mockedBackend();
    const store = new SettingsStore(save);
    await expect(store.update({ theme: "dark" })).resolves.toBe(false);
    expect(save).not.toHaveBeenCalled();
    expect(store.current).toBeNull();
  });
});

describe("app", () => {
  beforeEach(() => {
    backend.onSnapshot.mockResolvedValue(() => undefined);
    backend.onShipLog.mockResolvedValue(() => undefined);
    backend.snapshot.mockResolvedValue({ phase: "waiting", install: null, battle: null, notice: null });
    backend.settings.mockResolvedValue(initial);
    backend.appInfo.mockResolvedValue({ version: "0.1.0", hasBundledApplicationId: true });
    backend.shipLog.mockResolvedValue(emptyLog);
  });

  it("saves settings through the backend after start", async () => {
    backend.saveSettings.mockRejectedValue("disk full");
    await app.start();
    await expect(app.update({ theme: "dark" })).resolves.toBe(false);
    expect(backend.saveSettings).toHaveBeenCalledWith({ ...initial, theme: "dark" });
    expect(app.settings).toEqual(initial);
    expect(app.saveError).toBe("disk full");
  });

  it("keeps a ship log sent while it starts over the older one it asked for", async () => {
    const sent: ShipLog = { ...emptyLog, state: { kind: "ready" } };
    backend.onShipLog.mockImplementation(async (handler: (log: ShipLog) => void) => {
      handler(sent);
      return () => undefined;
    });
    await app.start();
    expect(app.log).toEqual(sent);
  });

  it("opens Settings at the one setting a player asked to see", () => {
    app.revealSetting("releaseNotes");
    expect(app.view).toBe("settings");
    expect(app.pendingSetting).toEqual({ key: "releaseNotes", marked: true });
  });
});
