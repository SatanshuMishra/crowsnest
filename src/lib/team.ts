import { chosenColumns, columnFor, statName, type StatColumn, type StatScope } from "./columns";
import { statModeBattles, type StatKind } from "./format";
import { tiersApply } from "./tiers";
import type { KarmaStates, Player, PlayerStats, Split, StatLine, StatMode, StatSource, TeamAverage } from "./types";

export const WEIGHT_CAP = 40;

const YEAR_SECONDS = 31_556_952;

export interface PlayerLines {
  overall: StatLine;
  ship: StatLine | null;
  sameClass: StatLine | null;
  karma: number | null;
  communityKarma: number | null;
  createdAt: number | null;
}

function played(line: StatLine | null): StatLine | null {
  return line && line.battles > 0 ? line : null;
}

export function playerLines(stats: PlayerStats, solo: boolean): PlayerLines | null {
  if (stats.kind !== "loaded") {
    return null;
  }
  return {
    overall: (solo ? stats.overallSolo : null) ?? stats.overall,
    ship: played((solo ? stats.shipSolo : null) ?? stats.ship),
    sameClass: played((solo ? stats.sameClassSolo : null) ?? stats.sameClass),
    karma: stats.karma,
    communityKarma: stats.communityKarma,
    createdAt: stats.createdAt,
  };
}

export type LineKind = Exclude<StatKind, "karma" | "communityKarma" | "accountAge">;

export function lineValue(line: StatLine, kind: LineKind): number | null {
  const detail = line.detail;
  switch (kind) {
    case "battles":
      return line.battles;
    case "winRate":
      return line.winRate;
    case "personalRating":
      return line.personalRating;
    case "survival":
      return line.survivalRate;
    case "damage":
      return line.avgDamage;
    case "frags":
      return line.avgFrags;
    case "xp":
      return line.avgXp;
    case "killRatio":
      return detail?.killRatio ?? null;
    case "planes":
      return detail?.avgPlanes ?? null;
    case "spotting":
      return detail?.avgSpotting ?? null;
    case "potential":
      return detail?.avgPotential ?? null;
    case "shipsSpotted":
      return detail?.avgShipsSpotted ?? null;
    case "capture":
      return detail?.avgCapture ?? null;
    case "defence":
      return detail?.avgDefence ?? null;
    default:
      return detail?.[kind] ?? null;
  }
}

function yearsSince(seconds: number | null): number | null {
  return seconds === null ? null : Math.max(0, Date.now() / 1000 - seconds) / YEAR_SECONDS;
}

function lineOf(lines: PlayerLines, scope: StatScope): StatLine | null {
  switch (scope) {
    case "ship":
      return lines.ship;
    case "class":
      return lines.sameClass;
    case "account":
      return lines.overall;
  }
}

export function columnValue(column: Pick<StatColumn, "scope" | "kind">, lines: PlayerLines): number | null {
  switch (column.kind) {
    case "karma":
      return lines.karma;
    case "communityKarma":
      return lines.communityKarma;
    case "accountAge":
      return yearsSince(lines.createdAt);
    default: {
      const line = lineOf(lines, column.scope);
      return line ? lineValue(line, column.kind) : null;
    }
  }
}

const UNRECORDED: Record<StatMode, readonly StatKind[]> = {
  random: [],
  ranked: ["capture", "defence"],
  clan: [],
  coop: [],
  operations: [
    "damage",
    "frags",
    "killRatio",
    "planes",
    "spotting",
    "potential",
    "shipsSpotted",
    "capture",
    "defence",
    "mainAccuracy",
    "torpedoAccuracy",
    "secondaryAccuracy",
    "maxDamage",
    "maxFrags",
    "maxXp",
    "maxPlanes",
  ],
};

export function absentKinds(source: StatSource): ReadonlySet<StatKind> {
  const unrated: readonly StatKind[] = tiersApply(source) ? [] : ["personalRating"];
  return new Set<StatKind>([...unrated, ...UNRECORDED[source.mode]]);
}

export function leftOutNote(ids: readonly string[], source: StatSource): string | null {
  const absent = absentKinds(source);
  const names = [
    ...new Set(
      chosenColumns(ids)
        .flatMap((id) => columnFor(id) ?? [])
        .filter((column) => absent.has(column.kind))
        .map((column) => statName(column.kind).toLowerCase()),
    ),
  ];
  return names.length === 0
    ? null
    : `Wargaming keeps no ${new Intl.ListFormat("en-GB", { type: "disjunction" }).format(names)} for ${statModeBattles(source.mode)}, so this battle leaves that out.`;
}

export function labelSuffix(tag: string | null, solo: boolean): string {
  return `${tag ? `, ${tag}` : ""}${solo ? ", solo" : ""}`;
}

export interface SheetSplit {
  id: Split;
  name: string;
  title: string;
  spoken: string;
}

function sentenceCase(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

const EVERY_SPLIT: readonly Split[] = ["all", "solo", "div2", "div3"];

const MODE_SPLITS: Record<StatMode, readonly Split[]> = {
  random: EVERY_SPLIT,
  ranked: EVERY_SPLIT,
  coop: EVERY_SPLIT,
  operations: ["all", "solo"],
  clan: ["all"],
};

export function hasSoloSplit(mode: StatMode): boolean {
  return MODE_SPLITS[mode].includes("solo");
}

export function sheetSplits(mode: StatMode): SheetSplit[] {
  const battles = statModeBattles(mode);
  const every: SheetSplit[] = [
    { id: "all", name: "All", title: `All ${battles}`, spoken: "all battles" },
    { id: "solo", name: "Solo", title: `${sentenceCase(battles)} played without a division`, spoken: "solo" },
    { id: "div2", name: "Div 2", title: `${sentenceCase(battles)} in a two-player division`, spoken: "two-player division" },
    { id: "div3", name: "Div 3", title: `${sentenceCase(battles)} in a three-player division`, spoken: "three-player division" },
  ];
  return every.filter((split) => MODE_SPLITS[mode].includes(split.id));
}

export function splitNote(mode: StatMode): string | null {
  const splits = MODE_SPLITS[mode];
  if (splits.includes("div2")) {
    return "Solo leaves out battles played in a division. Div 2 and Div 3 count only battles in a division of two or three players.";
  }
  return splits.includes("solo") ? "Solo leaves out battles played in a division." : null;
}

const BUILT_FROM_SHIP_STATS: ReadonlySet<StatKind> = new Set<StatKind>(["personalRating"]);

export function awaitsShipStats(stats: PlayerStats, scope: StatScope, kind: StatKind | null): boolean {
  if (stats.kind !== "loaded" || stats.shipState !== "pending") {
    return false;
  }
  return scope !== "account" || (kind !== null && BUILT_FROM_SHIP_STATS.has(kind));
}

const KARMA_GAPS = {
  karma: { silent: "Wargaming did not answer", unknown: "Wargaming gave no karma" },
  communityKarma: { silent: "wows-karma.com did not answer", unknown: "Not on wows-karma.com yet" },
} as const;

function isKarma(kind: StatKind): kind is keyof KarmaStates {
  return kind in KARMA_GAPS;
}

export function awaitsKarma(kind: StatKind, value: number | null, states: KarmaStates): boolean {
  return isKarma(kind) && value === null && states[kind] === "pending";
}

export function karmaGap(kind: StatKind, states: KarmaStates): string | undefined {
  if (!isKarma(kind)) {
    return undefined;
  }
  return states[kind] === "unavailable" ? KARMA_GAPS[kind].silent : KARMA_GAPS[kind].unknown;
}

export const KARMA_SETTLED: KarmaStates = { karma: "ready", communityKarma: "ready" };

export interface Sample {
  value: number;
  battles: number;
}

function sum(values: readonly number[]): number {
  return values.reduce((total, value) => total + value, 0);
}

export function median(values: readonly number[]): number | null {
  if (values.length === 0) {
    return null;
  }
  const sorted = [...values].sort((left, right) => left - right);
  const middle = Math.floor(sorted.length / 2);
  const upper = sorted[middle] ?? 0;
  if (sorted.length % 2 === 1) {
    return upper;
  }
  return ((sorted[middle - 1] ?? upper) + upper) / 2;
}

export function averageOf(samples: readonly Sample[], method: TeamAverage): number | null {
  if (samples.length === 0) {
    return null;
  }
  if (method === "median") {
    return median(samples.map((sample) => sample.value));
  }
  if (method === "weighted") {
    const weighted = samples.map((sample) => ({
      value: sample.value,
      weight: Math.min(Math.max(sample.battles, 0), WEIGHT_CAP),
    }));
    const totalWeight = sum(weighted.map((entry) => entry.weight));
    if (totalWeight === 0) {
      return null;
    }
    return sum(weighted.map((entry) => entry.value * entry.weight)) / totalWeight;
  }
  return sum(samples.map((sample) => sample.value)) / samples.length;
}

export interface TeamSummary {
  personalRating: number | null;
  shipWinRate: number | null;
  accountPersonalRating: number | null;
  accountWinRate: number | null;
  battles: number | null;
  withStats: number;
  total: number;
}

function samplesOf(lines: readonly PlayerLines[], scope: StatScope, kind: LineKind): Sample[] {
  return lines.flatMap((entry) => {
    const line = lineOf(entry, scope);
    const value = line ? lineValue(line, kind) : null;
    return line && value !== null && Number.isFinite(value) ? [{ value, battles: line.battles }] : [];
  });
}

export function summarizeTeam(players: readonly Player[], method: TeamAverage, solo: boolean): TeamSummary {
  const lines = players.flatMap((player) => {
    const found = playerLines(player.stats, solo);
    return found ? [found] : [];
  });
  return {
    personalRating: averageOf(samplesOf(lines, "ship", "personalRating"), method),
    shipWinRate: averageOf(samplesOf(lines, "ship", "winRate"), method),
    accountPersonalRating: averageOf(samplesOf(lines, "account", "personalRating"), method),
    accountWinRate: averageOf(samplesOf(lines, "account", "winRate"), method),
    battles: averageOf(samplesOf(lines, "account", "battles"), method === "weighted" ? "mean" : method),
    withStats: lines.length,
    total: players.length,
  };
}

export function coverageLabel(summary: Pick<TeamSummary, "withStats" | "total">): string {
  return `${summary.withStats} of ${summary.total} with stats`;
}

const AVERAGE_NAMES: Record<TeamAverage, string> = {
  mean: "Mean",
  weighted: "Weighted by battles, capped at 40 per player",
  median: "Median",
};

export function averageName(method: TeamAverage): string {
  return AVERAGE_NAMES[method];
}
