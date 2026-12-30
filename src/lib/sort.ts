import { columnFor, type ColumnGroup } from "./columns";
import { columnValue, playerLines } from "./team";
import type { ColumnSort, Player } from "./types";

export const PLAYER_COLUMN = "player";
export const SHIP_COLUMN = "ship";

export interface TeamRow {
  key: string;
  player: Player;
}

export function teamRows(players: readonly Player[]): TeamRow[] {
  return players.map((player, index) => {
    const earlier = players.slice(0, index).filter((other) => other.name === player.name).length;
    return { key: earlier === 0 ? player.name : `${player.name}#${earlier}`, player };
  });
}

export function nextSort(current: ColumnSort | null, column: string): ColumnSort {
  return { column, descending: current?.column === column ? !current.descending : false };
}

export function sortApplies(sort: ColumnSort | null, groups: readonly ColumnGroup[]): boolean {
  if (sort === null) {
    return false;
  }
  return (
    sort.column === PLAYER_COLUMN ||
    sort.column === SHIP_COLUMN ||
    groups.some((group) => group.columns.some((column) => column.id === sort.column))
  );
}

export function sortName(sort: ColumnSort): string {
  if (sort.column === PLAYER_COLUMN) {
    return "Player name";
  }
  if (sort.column === SHIP_COLUMN) {
    return "Ship";
  }
  return columnFor(sort.column)?.name ?? sort.column;
}

export function sortDirection(sort: ColumnSort): string {
  if (sort.column === PLAYER_COLUMN) {
    return sort.descending ? "Z to A" : "A to Z";
  }
  if (sort.column === SHIP_COLUMN) {
    return sort.descending ? "highest tier first" : "lowest tier first";
  }
  return sort.descending ? "highest first" : "lowest first";
}

export type SortKey = number | string;

const NAMES = new Intl.Collator("en", { sensitivity: "base", numeric: true });

function compareKeys(left: SortKey, right: SortKey): number {
  return typeof left === "number" && typeof right === "number"
    ? left - right
    : NAMES.compare(String(left), String(right));
}

export function sortedBy<T>(items: readonly T[], keysOf: (item: T) => readonly SortKey[] | null, descending: boolean): T[] {
  const keyed = items.map((item, index) => ({ item, index, keys: keysOf(item) }));
  const ranked = [...keyed].sort((left, right) => {
    if (left.keys === null || right.keys === null) {
      return left.keys === right.keys ? left.index - right.index : left.keys === null ? 1 : -1;
    }
    const rightKeys = right.keys;
    const difference = left.keys
      .map((key, position) => compareKeys(key, rightKeys[position] ?? key))
      .find((result) => result !== 0);
    return difference === undefined ? left.index - right.index : descending ? -difference : difference;
  });
  return ranked.map((entry) => entry.item);
}

function keysFor(player: Player, column: string, solo: boolean): readonly SortKey[] | null {
  if (column === PLAYER_COLUMN) {
    return [player.name];
  }
  if (column === SHIP_COLUMN) {
    return player.ship ? [player.ship.tier, player.ship.name] : null;
  }
  const stat = columnFor(column);
  const lines = stat ? playerLines(player.stats, solo) : null;
  const value = stat && lines ? columnValue(stat, lines) : null;
  return value === null || !Number.isFinite(value) ? null : [value];
}

export function sortRows(rows: readonly TeamRow[], sort: ColumnSort | null, solo: boolean): TeamRow[] {
  if (sort === null) {
    return [...rows];
  }
  return sortedBy(rows, (row) => keysFor(row.player, sort.column, solo), sort.descending);
}
