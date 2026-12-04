import { formatInteger, MISSING } from "./format";
import type {
  CaptainBuild,
  CaptainImpacts,
  CaptainReport,
  ImpactEffect,
  ImpactUnit,
  Relation,
  ShipClass,
  SkillCatalog,
  SkillCondition,
  SkillGrid,
  SkillImpact,
  SkillSlot,
} from "./types";

export const MAX_POINTS = 21;
export const SKILL_COSTS: readonly number[] = [1, 2, 3, 4];

export interface SkillRow {
  cost: number;
  skills: SkillSlot[];
}

export type CaptainView =
  | { kind: "loading" }
  | { kind: "failed"; reason: string }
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

export function showsCaptainBuild(relation: Relation): boolean {
  return relation !== "enemy";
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

export type ImpactsById = ReadonlyMap<number, SkillImpact>;

export const NO_IMPACTS: ImpactsById = new Map();

export function impactsFor(impacts: CaptainImpacts, battleId: string, playerName: string): ImpactsById | null {
  if (impacts.battleId !== battleId || !Object.hasOwn(impacts.players, playerName)) {
    return null;
  }
  return new Map((impacts.players[playerName] ?? []).map((impact) => [impact.id, impact]));
}

const CONDITIONS: Record<SkillCondition, string> = {
  undetected: "Applies only while the ship is undetected.",
  detected: "Applies only while the ship is detected.",
  enemyNearby: "Applies only while an enemy is within range.",
  noEnemyNearby: "Applies only while no enemy is within detection range.",
  outnumbered: "Applies only while the team is outnumbered nearby.",
  airDefenseActive: "Applies only while the ship’s AA defense is active.",
  consumableActive: "Applies only while a consumable is active.",
  lowBattery: "Applies only while the submarine’s battery is low.",
  damaged: "Shown at half hit points; the effect grows as the ship loses hit points.",
  stacking: "Shown at one stack; the effect grows as stacks build up.",
  other: "Applies only in certain situations.",
};

export function conditionSentence(condition: SkillCondition): string {
  return CONDITIONS[condition];
}

const PERCENT_DECIMALS_BELOW = 10;
const PLAIN_GROUPED_FROM = 100;

function fixed(value: number, digits: number): string {
  const text = value.toFixed(digits);
  return Number(text) === 0 ? (0).toFixed(digits) : text;
}

function formatPercent(value: number): string {
  const tenths = Number(value.toFixed(1));
  return Math.abs(tenths) < PERCENT_DECIMALS_BELOW ? `${fixed(value, 1)}%` : `${fixed(value, 0)}%`;
}

function formatPlain(value: number): string {
  return Math.abs(value) >= PLAIN_GROUPED_FROM ? formatInteger(value) : String(Number(value.toFixed(2)));
}

const UNIT_FORMATS: Record<ImpactUnit, (value: number) => string> = {
  kilometres: (value) => `${fixed(value, 1)} km`,
  metres: (value) => `${formatInteger(value)} m`,
  millimetres: (value) => `${formatInteger(value)} mm`,
  seconds: (value) => `${fixed(value, 1)} s`,
  knots: (value) => `${fixed(value, 1)} kn`,
  degreesPerSecond: (value) => `${fixed(value, 1)}°/s`,
  percent: formatPercent,
  hitPoints: formatInteger,
  count: formatInteger,
  plain: formatPlain,
};

export function formatImpact(value: number, unit: ImpactUnit): string {
  return Number.isFinite(value) ? UNIT_FORMATS[unit](value) : MISSING;
}

export interface ImpactRow {
  label: string;
  before: string;
  after: string;
  effect: ImpactEffect;
}

export function visibleLines(impact: SkillImpact | null): ImpactRow[] {
  return (impact?.lines ?? [])
    .map((line) => ({
      label: line.label,
      before: formatImpact(line.before, line.unit),
      after: formatImpact(line.after, line.unit),
      effect: line.effect,
    }))
    .filter((row) => row.before !== row.after);
}

export function impactHeading(learned: boolean): string {
  return learned ? "On this ship" : "If learned";
}

export function learnedStatus(learned: boolean): string {
  return learned ? "Learned" : "Not learned";
}

const SPOKEN_EFFECTS: Record<ImpactEffect, string> = {
  better: ", better",
  worse: ", worse",
  neutral: "",
};

export function spokenEffect(effect: ImpactEffect): string {
  return SPOKEN_EFFECTS[effect];
}

function nearestColumn(skills: readonly SkillSlot[], column: number): SkillSlot | null {
  return skills.reduce<SkillSlot | null>(
    (best, skill) => (best === null || Math.abs(skill.column - column) < Math.abs(best.column - column) ? skill : best),
    null,
  );
}

function filledRows(rows: readonly SkillRow[]): SkillRow[] {
  return rows.filter((row) => row.skills.length > 0);
}

export function neighbour(rows: readonly SkillRow[], from: SkillSlot, key: string): SkillSlot | null {
  const index = rows.findIndex((row) => row.skills.some((skill) => skill.id === from.id));
  const row = rows[index]?.skills;
  if (!row) {
    return null;
  }
  switch (key) {
    case "ArrowRight":
      return row.find((skill) => skill.column > from.column) ?? null;
    case "ArrowLeft":
      return row.filter((skill) => skill.column < from.column).at(-1) ?? null;
    case "Home":
      return row[0] ?? null;
    case "End":
      return row.at(-1) ?? null;
    case "ArrowDown":
      return nearestColumn(filledRows(rows.slice(index + 1))[0]?.skills ?? [], from.column);
    case "ArrowUp":
      return nearestColumn(filledRows(rows.slice(0, index)).at(-1)?.skills ?? [], from.column);
    default:
      return null;
  }
}

export function tabStop(rows: readonly SkillRow[], focused: number | null): number | null {
  const ids = rows.flatMap((row) => row.skills.map((skill) => skill.id));
  return focused !== null && ids.includes(focused) ? focused : (ids[0] ?? null);
}

export interface VerticalSpan {
  top: number;
  bottom: number;
}

export function cardTop(tile: VerticalSpan, area: VerticalSpan, height: number, gap: number): number {
  const below = tile.bottom + gap;
  const above = tile.top - gap - height;
  return below + height <= area.bottom || above < area.top ? below : above;
}
