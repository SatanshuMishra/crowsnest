import { matchType } from "../format";
import type { Battle, Phase } from "../types";
import { GAME_MODES, modeLabel, modesOf, OCCASIONAL_MODES, type CatalogIndex } from "./catalog.svelte";
import type { BattleInfo } from "./store.svelte";

export interface BattleSource {
  phase: Phase;
  battle: Pick<Battle, "arena"> | null;
}

const BATTLE_PHASES: ReadonlySet<Phase> = new Set<Phase>(["loading", "inBattle"]);
const NAMED_MODES = [...GAME_MODES, ...OCCASIONAL_MODES];

export function mapIdOf(mapName: string): string {
  const parts = mapName.split("/").map((part) => part.trim());
  return parts.filter((part) => part !== "").at(-1) ?? "";
}

function modeName(index: CatalogIndex, mapId: string, modeId: string, fallback: string): string {
  const named =
    modesOf(index, { id: mapId }).find((mode) => mode.id === modeId) ?? NAMED_MODES.find((mode) => mode.id === modeId);
  return named?.label ?? (modeId ? modeLabel(modeId) : fallback);
}

export function battleInfo(source: BattleSource | null, index: CatalogIndex): BattleInfo | null {
  const battle = source?.battle;
  if (!source || !battle || !BATTLE_PHASES.has(source.phase)) return null;
  const { arena } = battle;
  const mapId = mapIdOf(arena.mapName);
  if (!mapId) return null;
  const modeId = arena.scenario.trim();
  const type = matchType(arena.gameType, arena.matchGroup);
  return {
    mapId,
    modeId,
    mapName: index.mapsById.get(mapId)?.name ?? (arena.mapDisplayName.trim() || mapId),
    modeLabel: modeName(index, mapId, modeId, type),
    matchType: type,
  };
}

export function sameBattle(a: BattleInfo | null, b: BattleInfo | null): boolean {
  if (a === null || b === null) return a === b;
  return (
    a.mapId === b.mapId &&
    a.modeId === b.modeId &&
    a.mapName === b.mapName &&
    a.modeLabel === b.modeLabel &&
    a.matchType === b.matchType
  );
}
