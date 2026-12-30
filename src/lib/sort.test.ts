import { describe, expect, it } from "vitest";
import { columnGroups } from "./columns";
import {
  PLAYER_COLUMN,
  SHIP_COLUMN,
  nextSort,
  sortApplies,
  sortDirection,
  sortName,
  sortRows,
  teamRows,
} from "./sort";
import type { ColumnSort, Player, PlayerStats, Ship, StatLine } from "./types";

const WIN_RATE = "ship.winRate";
const lowestFirst: ColumnSort = { column: WIN_RATE, descending: false };
const highestFirst: ColumnSort = { column: WIN_RATE, descending: true };

function line(winRate: number | null): StatLine {
  return {
    battles: 100,
    wins: 50,
    winRate,
    avgDamage: null,
    avgFrags: null,
    avgXp: null,
    survivalRate: null,
    personalRating: null,
    detail: null,
  };
}

function loaded(ship: StatLine | null, shipSolo: StatLine | null = null): PlayerStats {
  return {
    kind: "loaded",
    accountId: 1,
    overall: line(50),
    overallSolo: null,
    overallDiv2: null,
    overallDiv3: null,
    ship,
    shipSolo,
    shipDiv2: null,
    shipDiv3: null,
    sameClass: null,
    sameClassSolo: null,
    shipState: "ready",
    createdAt: null,
    karma: null,
    communityKarma: null,
  };
}

function player(name: string, stats: PlayerStats, ship: Ship | null = null): Player {
  return {
    name,
    relation: "ally",
    clanTag: null,
    clanId: null,
    ship,
    shipId: ship?.id ?? 0,
    expected: null,
    division: null,
    stats,
  };
}

function winner(name: string, winRate: number): Player {
  return player(name, loaded(line(winRate)));
}

function vessel(name: string, tier: number): Ship {
  return { id: tier, name, tier, class: "cruiser", nation: "usa", isPremium: false, isSpecial: false };
}

function order(players: readonly Player[], sort: ColumnSort | null, solo = false): string[] {
  return sortRows(teamRows(players), sort, solo).map((row) => row.player.name);
}

describe("pressing a column head", () => {
  const team = [winner("Middle", 50), winner("Best", 60), winner("Worst", 40)];

  it("sorts lowest first, then flips on the second press", () => {
    const first = nextSort(null, WIN_RATE);
    const second = nextSort(first, WIN_RATE);
    expect(order(team, first)).toEqual(["Worst", "Middle", "Best"]);
    expect(order(team, second)).toEqual(["Best", "Middle", "Worst"]);
    expect(order(team, nextSort(second, WIN_RATE))).toEqual(["Worst", "Middle", "Best"]);
  });

  it("starts lowest first again on another column", () => {
    expect(nextSort(highestFirst, "account.battles")).toEqual({ column: "account.battles", descending: false });
  });
});

describe("sortRows", () => {
  it("keeps players without a value last, in the default order, in both directions", () => {
    const team = [
      player("Hidden", { kind: "hidden", accountId: 2 }),
      winner("Low", 40),
      player("Bot", { kind: "bot" }),
      player("Pending", { kind: "pending" }),
      winner("High", 60),
      player("New to the ship", loaded(null)),
    ];
    const without = ["Hidden", "Bot", "Pending", "New to the ship"];
    expect(order(team, lowestFirst)).toEqual(["Low", "High", ...without]);
    expect(order(team, highestFirst)).toEqual(["High", "Low", ...without]);
  });

  it("keeps the default order between equal players in both directions", () => {
    const team = [winner("Second to none", 55), winner("Also 55", 55), winner("Low", 40)];
    expect(order(team, lowestFirst)).toEqual(["Low", "Second to none", "Also 55"]);
    expect(order(team, highestFirst)).toEqual(["Second to none", "Also 55", "Low"]);
  });

  it("moves a player into place when their answer arrives late", () => {
    const rest = [winner("Low", 40), winner("High", 60)];
    expect(order([player("Late", { kind: "pending" }), ...rest], lowestFirst)).toEqual(["Low", "High", "Late"]);
    expect(order([winner("Late", 50), ...rest], lowestFirst)).toEqual(["Low", "Late", "High"]);
  });

  it("follows the Solo setting", () => {
    const team = [player("Division", loaded(line(60), line(40))), player("Alone", loaded(line(50), line(55)))];
    expect(order(team, highestFirst, false)).toEqual(["Division", "Alone"]);
    expect(order(team, highestFirst, true)).toEqual(["Alone", "Division"]);
  });

  it("sorts names as a person would, whatever their case", () => {
    const team = ["beta", "Captain10", "captain9", "Alpha"].map((name) => winner(name, 50));
    expect(order(team, { column: PLAYER_COLUMN, descending: false })).toEqual(["Alpha", "beta", "captain9", "Captain10"]);
  });

  it("sorts ships by tier and then name, with an unknown ship last", () => {
    const team = [
      player("Unknown", { kind: "bot" }),
      player("Ten B", { kind: "bot" }, vessel("Zao", 10)),
      player("Eight", { kind: "bot" }, vessel("Zieten", 8)),
      player("Ten A", { kind: "bot" }, vessel("Des Moines", 10)),
    ];
    expect(order(team, { column: SHIP_COLUMN, descending: false })).toEqual(["Eight", "Ten A", "Ten B", "Unknown"]);
    expect(order(team, { column: SHIP_COLUMN, descending: true })).toEqual(["Ten B", "Ten A", "Eight", "Unknown"]);
  });
});

describe("sortApplies", () => {
  it("falls back to the default order once the sorted column is no longer shown", () => {
    const team = [winner("High", 60), winner("Low", 40)];
    const orderWith = (columns: string[]) =>
      order(team, sortApplies(lowestFirst, columnGroups(columns)) ? lowestFirst : null);
    expect(orderWith(["ship.battles", WIN_RATE])).toEqual(["Low", "High"]);
    expect(orderWith(["ship.battles"])).toEqual(["High", "Low"]);
  });

  it("always applies to the player and ship columns, which cannot be taken away", () => {
    const groups = columnGroups(["ship.battles"]);
    expect(sortApplies({ column: PLAYER_COLUMN, descending: false }, groups)).toBe(true);
    expect(sortApplies({ column: SHIP_COLUMN, descending: true }, groups)).toBe(true);
  });
});

describe("teamRows", () => {
  it("gives players who share a name a row each", () => {
    const rows = teamRows([winner(":Bot:", 50), winner("Captain", 50), winner(":Bot:", 50)]);
    expect(new Set(rows.map((row) => row.key)).size).toBe(3);
  });
});

describe("the spoken sort", () => {
  it.each([
    [{ column: PLAYER_COLUMN, descending: false }, "Player name", "A to Z"],
    [{ column: SHIP_COLUMN, descending: true }, "Ship", "highest tier first"],
    [{ column: "account.winRate", descending: false }, "Account win rate", "lowest first"],
    [{ column: "ship.damage", descending: true }, "Average damage in this ship", "highest first"],
  ])("names %o", (sort, name, direction) => {
    expect(sortName(sort)).toBe(name);
    expect(sortDirection(sort)).toBe(direction);
  });
});
