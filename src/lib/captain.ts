import type { CaptainBuild, CaptainReport, ShipClass, SkillCatalog, SkillGrid, SkillSlot } from "./types";

export const MAX_POINTS = 21;
export const SKILL_COSTS: readonly number[] = [1, 2, 3, 4];
export const REPORT_POLL_MS = 5_000;

export interface SkillRow {
  cost: number;
  skills: SkillSlot[];
}

export type CaptainView =
  | { kind: "loading" }
  | { kind: "failed"; reason: string }
  | { kind: "notSpotted" }
  | { kind: "unknown" }
  | { kind: "noGrid" }
  | { kind: "learned"; grid: SkillGrid; learned: SkillSlot[] };

export const LOADING_VIEW: CaptainView = { kind: "loading" };

const UNMATCHED: CaptainBuild = { kind: "unknown" };

export function gridFor(catalog: SkillCatalog, shipClass: ShipClass): SkillGrid | null {
  return catalog.grids.find((grid) => grid.shipClass === shipClass) ?? null;
}

export function gridColumns(grid: SkillGrid): number {
  return Math.max(1, ...grid.skills.map((skill) => skill.column));
}

export function skillRows(grid: SkillGrid): SkillRow[] {
  return SKILL_COSTS.map((cost) => ({
    cost,
    skills: grid.skills.filter((skill) => skill.cost === cost).sort((a, b) => a.column - b.column),
  }));
}

export function learnedSkills(grid: SkillGrid, ids: readonly number[]): SkillSlot[] {
  const learned = new Set(ids);
  return grid.skills
    .filter((skill) => learned.has(skill.id))
    .sort((a, b) => a.cost - b.cost || a.column - b.column);
}

export function pointsSpent(skills: readonly SkillSlot[]): number {
  return skills.reduce((total, skill) => total + skill.cost, 0);
}

export function buildFor(report: CaptainReport, battleId: string, playerName: string): CaptainBuild | null {
  if (report.battleId !== battleId) {
    return null;
  }
  return Object.hasOwn(report.players, playerName) ? (report.players[playerName] ?? UNMATCHED) : UNMATCHED;
}

export function keepPolling(build: CaptainBuild | null): boolean {
  return build?.kind !== "learned";
}

export function captainView(build: CaptainBuild, shipClass: ShipClass, catalog: SkillCatalog | null): CaptainView {
  if (build.kind !== "learned") {
    return { kind: build.kind };
  }
  const grid = catalog ? gridFor(catalog, shipClass) : null;
  return grid ? { kind: "learned", grid, learned: learnedSkills(grid, build.skills) } : { kind: "noGrid" };
}

export function pointsLabel(points: number): string {
  return points === 1 ? "1 point" : `${points} points`;
}

export function spentLabel(points: number): string {
  return `${points} of ${pointsLabel(MAX_POINTS)}`;
}

export function skillTitle(skill: SkillSlot): string {
  return `${skill.name}, ${pointsLabel(skill.cost)}`;
}

export function skillLabel(skill: SkillSlot, learned: boolean): string {
  return `${skillTitle(skill)}, ${learned ? "learned" : "not learned"}`;
}

export function skillInitials(name: string): string {
  const words = name.split(/\s+/).filter((word) => word.length > 0);
  const capitalised = words.filter((word) => /^[\p{Lu}\p{N}]/u.test(word));
  const chosen = capitalised.length > 0 ? capitalised : words;
  return chosen
    .slice(0, 2)
    .map((word) => word.charAt(0).toUpperCase())
    .join("");
}

export function cacheByKey<K, V>(load: (key: K) => Promise<V>): (key: K) => Promise<V> {
  const entries = new Map<K, Promise<V>>();
  return (key) => {
    const cached = entries.get(key);
    if (cached) {
      return cached;
    }
    const pending = load(key);
    entries.set(key, pending);
    pending.catch(() => {
      if (entries.get(key) === pending) {
        entries.delete(key);
      }
    });
    return pending;
  };
}
