import { GAME_MAP_NAMES } from "./mapNames";
import type { Region, ShipClass, StatMode, StatSource } from "./types";

export const MISSING = "–";
export const THIN_SPACE = String.fromCharCode(0x2009);
export const MINUS = String.fromCharCode(0x2212);

export type StatKind =
  | "battles"
  | "winRate"
  | "personalRating"
  | "survival"
  | "damage"
  | "frags"
  | "killRatio"
  | "xp"
  | "planes"
  | "spotting"
  | "potential"
  | "shipsSpotted"
  | "capture"
  | "defence"
  | "mainAccuracy"
  | "torpedoAccuracy"
  | "secondaryAccuracy"
  | "maxDamage"
  | "maxFrags"
  | "maxXp"
  | "maxPlanes"
  | "karma"
  | "communityKarma"
  | "accountAge";

type Formatter = (value: number | null | undefined) => string;

const WIN_RATE_DECIMALS = 1;
const FRAGS_DECIMALS = 2;
const COUNT_DECIMALS = 1;
const THOUSAND = 1_000;
const MILLION = 1_000_000;

const DISPLAYED_DECIMALS: Record<StatKind, number> = {
  battles: 0,
  winRate: WIN_RATE_DECIMALS,
  personalRating: 0,
  survival: WIN_RATE_DECIMALS,
  damage: 0,
  frags: FRAGS_DECIMALS,
  killRatio: FRAGS_DECIMALS,
  xp: 0,
  planes: COUNT_DECIMALS,
  spotting: 0,
  potential: 0,
  shipsSpotted: COUNT_DECIMALS,
  capture: COUNT_DECIMALS,
  defence: COUNT_DECIMALS,
  mainAccuracy: WIN_RATE_DECIMALS,
  torpedoAccuracy: WIN_RATE_DECIMALS,
  secondaryAccuracy: WIN_RATE_DECIMALS,
  maxDamage: 0,
  maxFrags: 0,
  maxXp: 0,
  maxPlanes: 0,
  karma: 0,
  communityKarma: 0,
  accountAge: COUNT_DECIMALS,
};

function isPresent(value: number | null | undefined): value is number {
  return value !== null && value !== undefined && Number.isFinite(value);
}

export function displayedValue(kind: StatKind, value: number | null | undefined): number | null {
  if (!isPresent(value)) {
    return null;
  }
  const decimals = DISPLAYED_DECIMALS[kind];
  return decimals === 0 ? Math.round(value) : Number(value.toFixed(decimals));
}

export function formatInteger(value: number | null | undefined): string {
  if (!isPresent(value)) {
    return MISSING;
  }
  const rounded = Math.round(value) || 0;
  const grouped = Math.abs(rounded)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, THIN_SPACE);
  return rounded < 0 ? `-${grouped}` : grouped;
}

export function formatWinRate(value: number | null | undefined): string {
  return isPresent(value) ? `${value.toFixed(WIN_RATE_DECIMALS)}%` : MISSING;
}

export function formatFrags(value: number | null | undefined): string {
  return isPresent(value) ? value.toFixed(FRAGS_DECIMALS) : MISSING;
}

export function formatCount(value: number | null | undefined): string {
  return isPresent(value) ? value.toFixed(COUNT_DECIMALS) : MISSING;
}

export function formatCompact(value: number | null | undefined): string {
  if (!isPresent(value)) {
    return MISSING;
  }
  if (Math.round(value / THOUSAND) >= THOUSAND) {
    return `${(value / MILLION).toFixed(2)}M`;
  }
  return value >= THOUSAND ? `${Math.round(value / THOUSAND)}k` : formatInteger(value);
}

export function formatSigned(value: number | null | undefined, text: Formatter = formatInteger): string {
  if (!isPresent(value)) {
    return MISSING;
  }
  const shown = text(Math.abs(value));
  if (Number.parseFloat(shown) === 0) {
    return shown;
  }
  return value > 0 ? `+${shown}` : `${MINUS}${shown}`;
}

export function formatYears(value: number | null | undefined): string {
  return isPresent(value) ? `${value.toFixed(COUNT_DECIMALS)}${THIN_SPACE}y` : MISSING;
}

export const formatRating: Formatter = formatInteger;
export const formatDamage: Formatter = formatInteger;
export const formatXp: Formatter = formatInteger;

const STAT_FORMATTERS: Record<StatKind, Formatter> = {
  battles: formatInteger,
  winRate: formatWinRate,
  personalRating: formatRating,
  survival: formatWinRate,
  damage: formatDamage,
  frags: formatFrags,
  killRatio: formatFrags,
  xp: formatXp,
  planes: formatCount,
  spotting: formatDamage,
  potential: formatCompact,
  shipsSpotted: formatCount,
  capture: formatCount,
  defence: formatCount,
  mainAccuracy: formatWinRate,
  torpedoAccuracy: formatWinRate,
  secondaryAccuracy: formatWinRate,
  maxDamage: formatDamage,
  maxFrags: formatInteger,
  maxXp: formatXp,
  maxPlanes: formatInteger,
  karma: formatInteger,
  communityKarma: formatSigned,
  accountAge: formatYears,
};

export function formatStat(kind: StatKind, value: number | null | undefined): string {
  return STAT_FORMATTERS[kind](value);
}

const TYPICAL_VALUES: Record<StatKind, number> = {
  battles: 1234,
  winRate: 52.3,
  personalRating: 1234,
  survival: 38.2,
  damage: 45678,
  frags: 0.85,
  killRatio: 1.42,
  xp: 1234,
  planes: 3.4,
  spotting: 23456,
  potential: 1_234_567,
  shipsSpotted: 1.8,
  capture: 12.4,
  defence: 8.1,
  mainAccuracy: 31.2,
  torpedoAccuracy: 7.4,
  secondaryAccuracy: 24.6,
  maxDamage: 212345,
  maxFrags: 7,
  maxXp: 3456,
  maxPlanes: 42,
  karma: 128,
  communityKarma: 7,
  accountAge: 8.4,
};

export function placeholderFor(kind: StatKind): string {
  return formatStat(kind, TYPICAL_VALUES[kind]);
}

const ROMAN_STEPS: ReadonlyArray<readonly [number, string]> = [
  [10, "X"],
  [9, "IX"],
  [5, "V"],
  [4, "IV"],
  [1, "I"],
];

export function romanNumeral(value: number): string {
  if (!Number.isInteger(value) || value < 1 || value > 39) {
    return MISSING;
  }
  const [numerals] = ROMAN_STEPS.reduce<[string, number]>(
    ([written, left], [step, numeral]) => {
      const count = Math.floor(left / step);
      return [written + numeral.repeat(count), left - count * step];
    },
    ["", value],
  );
  return numerals;
}

export function mapName(displayName: string, mapPath = ""): string {
  const source = displayName.trim() || (mapPath.trim().split("/").pop() ?? "");
  const known = GAME_MAP_NAMES[source];
  if (known) {
    return known;
  }
  const name = source
    .replace(/^\d+_/, "")
    .replace(/_+/g, " ")
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .replace(/\s+/g, " ")
    .trim();
  return name || MISSING;
}

export function humanizeIdentifier(value: string): string {
  const words = value
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .split(/[\s_-]+/)
    .filter((word) => word.length > 0);
  return words
    .map((word, index) => {
      const isAcronym = word.length > 1 && word === word.toUpperCase() && /[A-Z]/.test(word);
      if (isAcronym) {
        return word;
      }
      const lower = word.toLowerCase();
      return index === 0 ? lower.charAt(0).toUpperCase() + lower.slice(1) : lower;
    })
    .join(" ");
}

const MATCH_GROUPS: Readonly<Record<string, string>> = {
  pvp: "Random battle",
  ranked: "Ranked battle",
  clan: "Clan battle",
  cooperative: "Co-op battle",
  pve: "Operation",
  event: "Event battle",
  brawl: "Brawl",
};

export function matchType(gameType: string, matchGroup: string): string {
  const known = MATCH_GROUPS[matchGroup.trim().toLowerCase()];
  if (known) {
    return known;
  }
  return humanizeIdentifier(gameType) || humanizeIdentifier(matchGroup) || MISSING;
}

const STAT_MODES: Record<StatMode, { name: string; battles: string }> = {
  random: { name: "Random", battles: "random battles" },
  ranked: { name: "Ranked", battles: "ranked battles" },
  coop: { name: "Co-op", battles: "co-op battles" },
  operations: { name: "Operations", battles: "operations" },
  clan: { name: "Clan", battles: "clan battles" },
};

export const RANDOM_SOURCE: StatSource = { mode: "random", fallback: false };

export function statModeName(mode: StatMode): string {
  return STAT_MODES[mode].name;
}

export function statModeBattles(mode: StatMode): string {
  return STAT_MODES[mode].battles;
}

export function sourceTag(source: StatSource): string | null {
  return source.mode === "random" && !source.fallback ? null : statModeName(source.mode);
}

export function fallbackReason(source: StatSource, playing: string): string | null {
  if (!source.fallback) {
    return null;
  }
  const missing = playing === MISSING ? "statistics for this mode" : `${playing} statistics`;
  return `Wargaming has no ${missing} for these players, so these are their Random battle statistics.`;
}

export interface ShipClassBadge {
  short: string;
  name: string;
}

const SHIP_CLASSES: Record<ShipClass, ShipClassBadge | null> = {
  destroyer: { short: "DD", name: "Destroyer" },
  cruiser: { short: "CA", name: "Cruiser" },
  battleship: { short: "BB", name: "Battleship" },
  airCarrier: { short: "CV", name: "Aircraft carrier" },
  submarine: { short: "SS", name: "Submarine" },
  unknown: null,
};

export function shipClassBadge(shipClass: ShipClass): ShipClassBadge | null {
  return SHIP_CLASSES[shipClass];
}

const REGIONS: Record<Region, { short: string; name: string }> = {
  eu: { short: "EU", name: "Europe" },
  na: { short: "NA", name: "North America" },
  asia: { short: "Asia", name: "Asia" },
};

export function divisionLetter(division: number): string {
  return String.fromCharCode("A".charCodeAt(0) + division - 1);
}

export function regionLabel(region: Region): string {
  return REGIONS[region].short;
}

export function regionName(region: Region): string {
  return REGIONS[region].name;
}

export function clientVersionLabel(version: string): string {
  return version.trim().replaceAll(",", ".");
}
