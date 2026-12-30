import { placeholderFor, type StatKind } from "./format";
import type { TextSize } from "./types";

export const MAX_COLUMNS = 8;
export const MIN_COLUMNS = 1;

export const SCOPES = ["ship", "class", "account"] as const;
export type StatScope = (typeof SCOPES)[number];

export type ColumnId = `${StatScope}.${StatKind}`;

export interface StatColumn {
  id: ColumnId;
  scope: StatScope;
  kind: StatKind;
  short: string;
  name: string;
}

export interface ColumnGroup {
  scope: StatScope;
  label: string;
  columns: StatColumn[];
}

interface ScopeName {
  label: string;
  help: string;
  phrase: (statistic: string) => string;
}

const SCOPE_NAMES: Record<StatScope, ScopeName> = {
  ship: {
    label: "This ship",
    help: "Only their battles in the ship they brought to this battle.",
    phrase: (statistic) => `${statistic} in this ship`,
  },
  class: {
    label: "This class",
    help: "Every ship of that type they have played, such as all their destroyers.",
    phrase: (statistic) => `${statistic} in this ship class`,
  },
  account: {
    label: "Account",
    help: "Every ship they have ever played.",
    phrase: (statistic) => `Account ${statistic.charAt(0).toLowerCase()}${statistic.slice(1)}`,
  },
};

interface StatName {
  short: string;
  name: string;
  scopes: readonly StatScope[];
  help: string;
  notice?: string;
}

const EVERY_SCOPE: readonly StatScope[] = SCOPES;
const ACCOUNT_ONLY: readonly StatScope[] = ["account"];

const STAT_NAMES: Record<StatKind, StatName> = {
  battles: {
    short: "Battles",
    name: "Battles",
    scopes: EVERY_SCOPE,
    help: "How many battles they have played. The more they have, the more you can trust their other numbers.",
  },
  winRate: {
    short: "WR",
    name: "Win rate",
    scopes: EVERY_SCOPE,
    help: "How many battles they win out of every 100. Around 50% is average.",
  },
  personalRating: {
    short: "PR",
    name: "Personal rating",
    scopes: EVERY_SCOPE,
    help: "One score for how well they play. It compares their damage, ships sunk and wins with what other players average in the same ships. Average is 1100 to 1350.",
  },
  survival: {
    short: "Surv",
    name: "Survival rate",
    scopes: EVERY_SCOPE,
    help: "How often their ship is still afloat when the battle ends.",
  },
  damage: {
    short: "Dmg",
    name: "Average damage",
    scopes: EVERY_SCOPE,
    help: "The damage they deal to enemy ships in an average battle.",
  },
  frags: {
    short: "Frags",
    name: "Average frags",
    scopes: EVERY_SCOPE,
    help: "The ships they sink in an average battle.",
  },
  killRatio: {
    short: "K/D",
    name: "Frags per loss",
    scopes: EVERY_SCOPE,
    help: "The ships they sink for each time they are sunk. Above 1 means they sink more ships than they lose.",
  },
  xp: {
    short: "XP",
    name: "Average experience",
    scopes: EVERY_SCOPE,
    help: "The experience they earn in an average battle. Premium account bonuses count, so they raise this number.",
  },
  planes: {
    short: "Planes",
    name: "Average planes shot down",
    scopes: EVERY_SCOPE,
    help: "The planes they shoot down in an average battle.",
  },
  spotting: {
    short: "Spot dmg",
    name: "Average spotting damage",
    scopes: EVERY_SCOPE,
    help: "The damage teammates deal, in an average battle, to enemies this player is spotting for them.",
  },
  potential: {
    short: "Pot dmg",
    name: "Average potential damage",
    scopes: EVERY_SCOPE,
    help: "The damage they could have taken in an average battle: every shell and torpedo that hit them or passed close. A high number means they draw a lot of fire.",
  },
  shipsSpotted: {
    short: "Spotted",
    name: "Average ships spotted",
    scopes: EVERY_SCOPE,
    help: "The enemy ships they are first to spot in an average battle.",
  },
  capture: {
    short: "Cap",
    name: "Average capture points",
    scopes: EVERY_SCOPE,
    help: "The points they earn for capturing in an average battle. A high number means they go for the objectives.",
  },
  defence: {
    short: "Def",
    name: "Average defence points",
    scopes: EVERY_SCOPE,
    help: "The points they earn in an average battle for stopping the enemy from capturing.",
  },
  mainAccuracy: {
    short: "Main hit",
    name: "Main battery accuracy",
    scopes: EVERY_SCOPE,
    help: "How many of their main gun shells hit, out of every 100 fired.",
  },
  torpedoAccuracy: {
    short: "Torp hit",
    name: "Torpedo accuracy",
    scopes: EVERY_SCOPE,
    help: "How many of their torpedoes hit, out of every 100 launched.",
  },
  secondaryAccuracy: {
    short: "Sec hit",
    name: "Secondary battery accuracy",
    scopes: EVERY_SCOPE,
    help: "How many shells from their secondary guns hit, out of every 100 fired. These are the smaller guns that fire on their own.",
  },
  maxDamage: {
    short: "Max dmg",
    name: "Highest damage",
    scopes: EVERY_SCOPE,
    help: "The most damage they have dealt in one battle.",
  },
  maxFrags: {
    short: "Max frags",
    name: "Most frags",
    scopes: EVERY_SCOPE,
    help: "The most ships they have sunk in one battle.",
  },
  maxXp: {
    short: "Max XP",
    name: "Highest experience",
    scopes: EVERY_SCOPE,
    help: "The most experience they have earned in one battle. Premium account bonuses count.",
  },
  maxPlanes: {
    short: "Max planes",
    name: "Most planes shot down",
    scopes: EVERY_SCOPE,
    help: "The most planes they have shot down in one battle.",
  },
  karma: {
    short: "Karma",
    name: "Karma",
    scopes: ACCOUNT_ONLY,
    help: "The game's own score for good behaviour. Compliments from other players raise it, and reports lower it.",
  },
  communityKarma: {
    short: "Comm karma",
    name: "Community karma",
    scopes: ACCOUNT_ONLY,
    help: "Votes other players leave on wows-karma.com, a fan website that is not part of the game. They also fill in Karma where Wargaming gives none.",
    notice: "Sends the account IDs of everyone in your battle to wows-karma.com.",
  },
  accountAge: {
    short: "Age",
    name: "Account age",
    scopes: ACCOUNT_ONLY,
    help: "How many years ago they made their account.",
  },
};

export interface StatFamily {
  title: string;
  kinds: readonly StatKind[];
}

export const STAT_FAMILIES: readonly StatFamily[] = [
  { title: "Results", kinds: ["battles", "winRate", "personalRating", "survival"] },
  { title: "Combat", kinds: ["damage", "frags", "killRatio", "xp", "planes"] },
  { title: "Teamwork", kinds: ["spotting", "shipsSpotted", "potential", "capture", "defence"] },
  { title: "Accuracy", kinds: ["mainAccuracy", "torpedoAccuracy", "secondaryAccuracy"] },
  { title: "Personal bests", kinds: ["maxDamage", "maxFrags", "maxXp", "maxPlanes"] },
  { title: "Player", kinds: ["karma", "communityKarma", "accountAge"] },
];

export const DEFAULT_COLUMNS: readonly ColumnId[] = [
  "ship.battles",
  "ship.winRate",
  "ship.personalRating",
  "ship.damage",
  "ship.frags",
  "account.battles",
  "account.winRate",
  "account.personalRating",
];

export interface ColumnPreset {
  id: string;
  label: string;
  about: string;
  columns: readonly ColumnId[];
}

export const PRESETS: readonly ColumnPreset[] = [
  {
    id: "standard",
    label: "Standard",
    about: "Five for their ship, three for their account.",
    columns: DEFAULT_COLUMNS,
  },
  {
    id: "ship",
    label: "Ship only",
    about: "Eight about the ship they brought.",
    columns: [
      "ship.battles",
      "ship.winRate",
      "ship.personalRating",
      "ship.damage",
      "ship.frags",
      "ship.xp",
      "ship.survival",
      "ship.maxDamage",
    ],
  },
  {
    id: "account",
    label: "Account only",
    about: "Eight about every ship they play, with karma.",
    columns: [
      "account.battles",
      "account.winRate",
      "account.personalRating",
      "account.damage",
      "account.frags",
      "account.killRatio",
      "account.survival",
      "account.karma",
    ],
  },
  {
    id: "teamwork",
    label: "Teamwork",
    about: "Spotting, drawing fire, capturing and karma.",
    columns: [
      "ship.battles",
      "ship.winRate",
      "ship.spotting",
      "ship.potential",
      "ship.capture",
      "ship.defence",
      "account.winRate",
      "account.karma",
    ],
  },
];

export function statName(kind: StatKind): string {
  return STAT_NAMES[kind].name;
}

export function plainStatName(kind: StatKind): string {
  const plain = STAT_NAMES[kind].name.replace(/^Average /, "");
  return plain.charAt(0).toUpperCase() + plain.slice(1);
}

export function statShort(kind: StatKind): string {
  return STAT_NAMES[kind].short;
}

export function statHelp(kind: StatKind): string {
  return STAT_NAMES[kind].help;
}

export function statNotice(kind: StatKind): string | null {
  return STAT_NAMES[kind].notice ?? null;
}

export function scopeLabel(scope: StatScope): string {
  return SCOPE_NAMES[scope].label;
}

export function scopeHelp(scope: StatScope): string {
  return SCOPE_NAMES[scope].help;
}

export function offers(scope: StatScope, kind: StatKind): boolean {
  return STAT_NAMES[kind].scopes.includes(scope);
}

function columnName(scope: StatScope, kind: StatKind): string {
  const { name, scopes } = STAT_NAMES[kind];
  return scopes.length === 1 ? name : SCOPE_NAMES[scope].phrase(name);
}

export function columnId(scope: StatScope, kind: StatKind): ColumnId {
  return `${scope}.${kind}`;
}

const CATALOGUE: ReadonlyMap<string, StatColumn> = new Map(
  (Object.keys(STAT_NAMES) as StatKind[]).flatMap((kind) =>
    STAT_NAMES[kind].scopes.map((scope): [string, StatColumn] => [
      columnId(scope, kind),
      { id: columnId(scope, kind), scope, kind, short: STAT_NAMES[kind].short, name: columnName(scope, kind) },
    ]),
  ),
);

export function columnFor(id: string): StatColumn | null {
  return CATALOGUE.get(id) ?? null;
}

function groupedIds(ids: readonly ColumnId[]): ColumnId[] {
  const columns = ids.flatMap((id) => columnFor(id) ?? []);
  const scopes = [...new Set(columns.map((column) => column.scope))];
  return scopes.flatMap((scope) => columns.filter((column) => column.scope === scope).map((column) => column.id));
}

export function chosenColumns(ids: readonly string[]): ColumnId[] {
  const known = [...new Set(ids.slice(0, MAX_COLUMNS))].flatMap((id) => columnFor(id)?.id ?? []);
  return known.length === 0 ? [...DEFAULT_COLUMNS] : groupedIds(known);
}

export function columnGroups(ids: readonly string[], absent: ReadonlySet<StatKind> = new Set()): ColumnGroup[] {
  const columns = chosenColumns(ids)
    .flatMap((id) => columnFor(id) ?? [])
    .filter((column) => !absent.has(column.kind));
  const scopes = [...new Set(columns.map((column) => column.scope))];
  return scopes.map((scope) => ({
    scope,
    label: scopeLabel(scope),
    columns: columns.filter((column) => column.scope === scope),
  }));
}

export function toggleColumn(ids: readonly string[], id: ColumnId): ColumnId[] {
  const chosen = chosenColumns(ids);
  if (chosen.includes(id)) {
    return chosen.length > MIN_COLUMNS ? chosen.filter((entry) => entry !== id) : chosen;
  }
  return chosen.length < MAX_COLUMNS ? groupedIds([...chosen, id]) : chosen;
}

function moved<T>(items: readonly T[], from: number, to: number): T[] {
  const moving = items[from];
  if (moving === undefined || to < 0 || to >= items.length || from === to) {
    return [...items];
  }
  const rest = items.filter((_, index) => index !== from);
  return [...rest.slice(0, to), moving, ...rest.slice(to)];
}

export function placeColumn(ids: readonly string[], id: ColumnId, position: number): ColumnId[] {
  const groups = columnGroups(ids);
  return groups.flatMap((group) => {
    const own = group.columns.map((column) => column.id);
    const from = own.indexOf(id);
    return from < 0 ? own : moved(own, from, Math.min(Math.max(position, 0), own.length - 1));
  });
}

export function placeGroup(ids: readonly string[], scope: StatScope, position: number): ColumnId[] {
  const groups = columnGroups(ids);
  const from = groups.findIndex((group) => group.scope === scope);
  const target = Math.min(Math.max(position, 0), groups.length - 1);
  return moved(groups, from, target).flatMap((group) => group.columns.map((column) => column.id));
}

export function presetOf(ids: readonly string[]): string | null {
  const chosen = chosenColumns(ids).join();
  return PRESETS.find((preset) => preset.columns.join() === chosen)?.id ?? null;
}

const CELL_PADDING_REM = 0.625;
const NAMES_REM = 12.75;
const ROOMY_NAMES_REM = 16.5;
const ROOT_FONT_PX = 16;

function headCharacterRem(character: string): number {
  if (/[mw]/i.test(character)) {
    return 0.68;
  }
  return /[ tilrf]/.test(character) ? 0.22 : 0.4;
}

function characterRem(character: string): number {
  if (/\d/.test(character)) {
    return 0.541;
  }
  if (character === "%") {
    return 0.82;
  }
  return /[a-z]/i.test(character) ? 0.6 : 0.2;
}

export function columnWidthRem(column: StatColumn): number {
  const value = [...placeholderFor(column.kind)].reduce((total, character) => total + characterRem(character), 0);
  const head = [...column.short].reduce((total, character) => total + headCharacterRem(character), 0);
  return Math.max(value, head) + CELL_PADDING_REM;
}

function columnsWidthRem(groups: readonly ColumnGroup[]): number {
  return groups.flatMap((group) => group.columns).reduce((total, column) => total + columnWidthRem(column), 0);
}

export function crampsNames(groups: readonly ColumnGroup[], tableWidth: number, textScale: number): boolean {
  return tableWidth / (ROOT_FONT_PX * textScale) - columnsWidthRem(groups) < ROOMY_NAMES_REM;
}

const TEAM_GAP_PX = 32;
const PAGE_MARGIN_PX = 48;

export function teamWidth(groups: readonly ColumnGroup[], textScale: number): number {
  return (columnsWidthRem(groups) + NAMES_REM) * ROOT_FONT_PX * textScale;
}

export function sitsSideBySide(groups: readonly ColumnGroup[], pageWidth: number, textScale: number): boolean {
  return (pageWidth - PAGE_MARGIN_PX - TEAM_GAP_PX) / 2 >= teamWidth(groups, textScale);
}

const TEXT_SCALES: Record<TextSize, number> = { small: 0.9, normal: 1, large: 1.15 };

export function textScale(size: TextSize): number {
  return TEXT_SCALES[size];
}
