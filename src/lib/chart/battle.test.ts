import { describe, expect, it } from "vitest";
import { battleInfo, type BattleSource } from "./battle";
import { indexCatalog } from "./catalog.svelte";
import type { ArenaInfo, Phase } from "../types";

const index = indexCatalog({
  build: 1,
  maps: [
    { id: "52_Britain", name: "Crash Zone Alpha", imageKm: 42, km: 42 },
    { id: "38_Canada", name: "Shatter", imageKm: 36, km: 36 },
  ],
  layouts: [
    { mapId: "52_Britain", modeId: "cvc_domination_brawl", caps: [] },
  ],
  ships: [],
});

function arena(patch: Partial<ArenaInfo>): ArenaInfo {
  return {
    startedAt: "2026-12-04T18:00:00Z",
    mapId: null,
    mapName: "spaces/38_Canada",
    mapDisplayName: "38_Canada",
    matchGroup: "pvp",
    gameType: "RandomBattle",
    scenario: "domination_3point",
    playersPerTeam: 12,
    playerName: "Captain",
    playerVehicle: "PASD021",
    clientVersion: "14.10",
    vehicles: [],
    ...patch,
  };
}

function snapshot(phase: Phase, patch: Partial<ArenaInfo> = {}): BattleSource {
  return { phase, battle: { arena: arena(patch) } };
}

describe("battleInfo", () => {
  it("names the map and mode of the battle being played from the game files", () => {
    expect(battleInfo(snapshot("inBattle"), index)).toEqual({
      mapId: "38_Canada",
      modeId: "domination_3point",
      mapName: "Shatter",
      modeLabel: "Domination",
      matchType: "Random battle",
    });
  });

  it("reads a mode only some maps have from that map", () => {
    const info = battleInfo(snapshot("loading", { mapName: "spaces/52_Britain", scenario: "cvc_domination_brawl", matchGroup: "clan" }), index);
    expect(info).toMatchObject({ mapId: "52_Britain", mapName: "Crash Zone Alpha", modeLabel: "Clan brawl", matchType: "Clan battle" });
  });

  it("falls back to the replay names for a map or mode the game files do not list", () => {
    const info = battleInfo(snapshot("inBattle", { mapName: "spaces/99_New", mapDisplayName: "Fresh Waters", scenario: "special_sprint" }), index);
    expect(info).toMatchObject({ mapId: "99_New", mapName: "Fresh Waters", modeLabel: "Special sprint" });
  });

  it("offers nothing between battles or before one is read", () => {
    expect(battleInfo(snapshot("waiting"), index)).toBeNull();
    expect(battleInfo({ phase: "inBattle", battle: null }, index)).toBeNull();
    expect(battleInfo(null, index)).toBeNull();
  });
});
