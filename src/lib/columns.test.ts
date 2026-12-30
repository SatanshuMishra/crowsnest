import { describe, expect, it } from "vitest";
import { markedColumn } from "./appearance";
import {
  DEFAULT_COLUMNS,
  PRESETS,
  chosenColumns,
  columnFor,
  columnGroups,
  placeColumn,
  placeGroup,
  presetOf,
  sitsSideBySide,
  textScale,
  toggleColumn,
} from "./columns";
import type { HighlightStat } from "./types";

const mixed = ["ship.battles", "ship.winRate", "ship.damage", "account.battles", "account.karma"];

describe("chosenColumns", () => {
  it.each([
    ["the default set when nothing is chosen", [], DEFAULT_COLUMNS],
    ["the default set when nothing chosen is known", ["shipRating", "ship.karma"], DEFAULT_COLUMNS],
    ["known columns once each", ["ship.xp", "ship.speed", "ship.xp", "ship.frags"], ["ship.xp", "ship.frags"]],
    [
      "columns of one scope together, in the order the scopes first appear",
      ["account.battles", "ship.damage", "account.winRate", "class.xp", "ship.frags"],
      ["account.battles", "account.winRate", "ship.damage", "ship.frags", "class.xp"],
    ],
    [
      "no more than eight",
      [...DEFAULT_COLUMNS, "account.karma", "account.xp"],
      DEFAULT_COLUMNS,
    ],
  ])("shows %s", (_, saved, shown) => {
    expect(chosenColumns(saved)).toEqual(shown);
  });
});

describe("columnGroups", () => {
  it("heads each scope with its name and keeps its columns in order", () => {
    expect(
      columnGroups(["class.winRate", ...mixed]).map((group) => [group.label, group.columns.map((column) => column.short)]),
    ).toEqual([
      ["This class", ["WR"]],
      ["This ship", ["Battles", "WR", "Dmg"]],
      ["Account", ["Battles", "Karma"]],
    ]);
  });
});

describe("toggleColumn", () => {
  it("adds a column to its own group and takes it away again", () => {
    const added = toggleColumn(mixed, "ship.xp");
    expect(added).toEqual([
      "ship.battles",
      "ship.winRate",
      "ship.damage",
      "ship.xp",
      "account.battles",
      "account.karma",
    ]);
    expect(toggleColumn(added, "ship.xp")).toEqual(mixed);
  });

  it("refuses a ninth column and keeps the last one", () => {
    expect(toggleColumn(DEFAULT_COLUMNS, "account.karma")).toEqual(DEFAULT_COLUMNS);
    expect(toggleColumn(["ship.battles"], "ship.battles")).toEqual(["ship.battles"]);
  });
});

describe("moving columns", () => {
  it.each([
    [2, ["ship.winRate", "ship.damage", "ship.battles"]],
    [1, ["ship.winRate", "ship.battles", "ship.damage"]],
    [99, ["ship.winRate", "ship.damage", "ship.battles"]],
    [-1, ["ship.battles", "ship.winRate", "ship.damage"]],
  ] as const)("places a column at %s without leaving its group", (position, ship) => {
    expect(placeColumn(mixed, "ship.battles", position)).toEqual([...ship, "account.battles", "account.karma"]);
  });

  it("moves a group with its columns in order", () => {
    expect(placeGroup(mixed, "account", 0)).toEqual([
      "account.battles",
      "account.karma",
      "ship.battles",
      "ship.winRate",
      "ship.damage",
    ]);
  });
});

describe("presetOf", () => {
  it("recognises every preset, and none in another order", () => {
    expect(PRESETS.map((preset) => presetOf(preset.columns))).toEqual(PRESETS.map((preset) => preset.id));
    expect(presetOf(placeColumn(DEFAULT_COLUMNS, "ship.battles", 1))).toBeNull();
    expect(presetOf([])).toBe("standard");
  });
});

describe("sitsSideBySide", () => {
  const KARMA_FOR_FRAGS = [...DEFAULT_COLUMNS.filter((column) => column !== "ship.frags"), "account.karma"];

  it.each([
    ["the standard columns in the window Crowsnest opens with", DEFAULT_COLUMNS, 1280, "normal", true],
    ["the standard columns in the smallest window", DEFAULT_COLUMNS, 960, "normal", false],
    ["karma for frags in that window after a move between screens", KARMA_FOR_FRAGS, 1279, "normal", true],
    ["one column in the smallest window", ["ship.battles"], 960, "normal", true],
    ["large text in the window Crowsnest opens with", DEFAULT_COLUMNS, 1280, "large", false],
    ["large text on a full HD screen", DEFAULT_COLUMNS, 1920, "large", true],
  ] as const)("decides for %s", (_, columns, width, size, beside) => {
    expect(sitsSideBySide(columnGroups(columns), width, textScale(size))).toBe(beside);
  });
});

describe("the column that sets the row highlight", () => {
  it.each<[HighlightStat, string]>([
    ["personalRating", "Personal rating in this ship"],
    ["shipWinRate", "Win rate in this ship"],
    ["accountWinRate", "Account win rate"],
    ["averageDamage", "Average damage in this ship"],
  ])("is a column of the table for %s", (highlightStat, name) => {
    expect(columnFor(markedColumn({ highlight: "edge", highlightStat }) ?? "")?.name).toBe(name);
  });
});
