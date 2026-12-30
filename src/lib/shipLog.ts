import { mapName, formatStat, formatSigned, MISSING, type StatKind } from "./format";
import { lineValue, type LineKind } from "./team";
import type { LogCount, LogEntry, ShipLog, ShipSheet, StatLine, StatMode, WeaponKind, WeaponRecord } from "./types";

export function sheetFor(log: ShipLog, mode: StatMode | null): ShipSheet | null {
  const sheetOf = (wanted: StatMode | null) => log.sheets.find((sheet) => sheet.mode === wanted);
  return sheetOf(mode) ?? sheetOf(log.mode) ?? log.sheets[0] ?? null;
}

export interface Change {
  text: string;
  effect: "better" | "worse" | "same";
}

export function sessionChange(kind: LineKind, sheet: ShipSheet): Change | null {
  const now = sheet.lines.all ? lineValue(sheet.lines.all, kind) : null;
  const before = sheet.sessionStart ? lineValue(sheet.sessionStart, kind) : null;
  if (now === null || before === null) {
    return null;
  }
  const text = formatSigned(now - before, (value) => formatStat(kind, value));
  const difference = Number.parseFloat(formatStat(kind, Math.abs(now - before)));
  if (kind === "battles" || difference === 0) {
    return { text, effect: "same" };
  }
  return { text, effect: now > before ? "better" : "worse" };
}

const CLOCK = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit" });
const DAY = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" });

export function clockLabel(at: string): string {
  return CLOCK.format(new Date(at));
}

export function entryTime(entry: LogEntry): string {
  return entry.thisSession ? clockLabel(entry.at) : DAY.format(new Date(entry.at));
}

export function entryTitle(entry: LogEntry): string {
  const when = new Date(entry.at);
  return `${DAY.format(when)}, ${CLOCK.format(when)}`;
}

export function entryPlace(entry: LogEntry): string {
  if (entry.battles > 1) {
    return `${entry.battles} battles`;
  }
  return entry.map === null ? MISSING : mapName(entry.map);
}

export function entryResult(entry: LogEntry): string {
  if (entry.battles > 1) {
    return `${entry.wins} won`;
  }
  if (entry.draws > 0) {
    return "Draw";
  }
  return entry.wins > 0 ? "Win" : "Loss";
}

export function entryFate(entry: LogEntry): string {
  if (entry.battles > 1) {
    return `${entry.survived} survived`;
  }
  return entry.survived > 0 ? "Survived" : "Sunk";
}

export function perBattle(entry: LogEntry, total: number): number {
  return total / Math.max(entry.battles, 1);
}

type RecordKey = "damage" | "frags" | "planes" | "xp";

const BESTS = { damage: "maxDamage", frags: "maxFrags", planes: "maxPlanes", xp: "maxXp" } as const;

export function setThisSession(sheet: Pick<ShipSheet, "entries" | "record" | "sessionStart">, key: RecordKey): boolean {
  const best = sheet.record[BESTS[key]] ?? 0;
  const before = sheet.sessionStart?.detail?.[BESTS[key]] ?? 0;
  const reached = (entry: LogEntry) => entry.thisSession && entry.battles === 1 && (entry[key] ?? 0) >= best;
  return best > before && sheet.entries.some(reached);
}

export function countLabel(count: LogCount): string {
  switch (count.kind) {
    case "playing":
      return "In battle. The numbers update when Wargaming has counted it.";
    case "counting":
      return "Waiting for Wargaming to count your last battle";
    case "late":
      return `Wargaming had not counted your last battle at ${clockLabel(count.checkedAt)}. Crowsnest looks again after the next one.`;
    case "current":
      return `Up to date at ${clockLabel(count.at)}`;
  }
}

export function accuracy(weapon: WeaponRecord): number | null {
  return weapon.shots === null || weapon.hits === null || weapon.shots === 0 ? null : (weapon.hits / weapon.shots) * 100;
}

const WEAPON_NAMES: Record<WeaponKind, string> = {
  main: "Main battery",
  secondary: "Secondary battery",
  torpedoes: "Torpedoes",
  aircraft: "Aircraft",
  ramming: "Ramming",
};

export interface WeaponRow extends WeaponRecord {
  kind: WeaponKind;
  name: string;
}

export function weaponRows(weapons: Record<WeaponKind, WeaponRecord>): WeaponRow[] {
  return (Object.keys(WEAPON_NAMES) as WeaponKind[])
    .map((kind) => ({ kind, name: WEAPON_NAMES[kind], ...weapons[kind] }))
    .filter((weapon) => (weapon.shots ?? 0) > 0 || weapon.frags > 0);
}

export function share(part: number, whole: number): number | null {
  return whole > 0 ? (part / whole) * 100 : null;
}

const RATIO_KINDS: ReadonlySet<StatKind> = new Set<StatKind>(["damage", "frags"]);

export function ratedInShip(kind: StatKind): boolean {
  return RATIO_KINDS.has(kind) || kind === "winRate" || kind === "personalRating";
}

export function averageRows(line: StatLine | null): LineKind[] {
  const rows: LineKind[] = [
    "battles",
    "winRate",
    "personalRating",
    "survival",
    "damage",
    "frags",
    "killRatio",
    "xp",
    "planes",
    "spotting",
    "potential",
    "shipsSpotted",
    "capture",
    "defence",
  ];
  return line === null ? rows : rows.filter((kind) => lineValue(line, kind) !== null);
}
