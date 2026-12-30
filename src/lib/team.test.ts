import { afterEach, describe, expect, it, vi } from "vitest";
import { columnGroups } from "./columns";
import type { Player, PlayerStats, StatDetail, StatLine, StatMode } from "./types";
import {
  WEIGHT_CAP,
  absentKinds,
  averageName,
  averageOf,
  awaitsKarma,
  awaitsShipStats,
  columnValue,
  coverageLabel,
  hasSoloSplit,
  karmaGap,
  labelSuffix,
  leftOutNote,
  lineValue,
  sheetSplits,
  splitNote,
  median,
  playerLines,
  summarizeTeam,
} from "./team";

function line(change: Partial<StatLine> = {}): StatLine {
  return {
    battles: 100,
    wins: 50,
    winRate: 50,
    avgDamage: 40000,
    avgFrags: 1,
    avgXp: 1200,
    survivalRate: 35,
    personalRating: 1200,
    detail: null,
    ...change,
  };
}

function loaded(change: Partial<Extract<PlayerStats, { kind: "loaded" }>> = {}): PlayerStats {
  return {
    kind: "loaded",
    accountId: 1,
    overall: line(),
    overallSolo: null,
    overallDiv2: null,
    overallDiv3: null,
    ship: line(),
    shipSolo: null,
    shipDiv2: null,
    shipDiv3: null,
    sameClass: null,
    sameClassSolo: null,
    shipState: "ready",
    createdAt: null,
    karma: null,
    communityKarma: null,
    ...change,
  };
}

function player(stats: PlayerStats, name = "Captain"): Player {
  return {
    name,
    relation: "ally",
    clanTag: null,
    clanId: null,
    ship: null,
    shipId: 1,
    expected: null,
    division: null,
    stats,
  };
}

describe("playerLines", () => {
  it("returns nothing for players without loaded stats", () => {
    expect(playerLines({ kind: "pending" }, false)).toBeNull();
    expect(playerLines({ kind: "bot" }, false)).toBeNull();
    expect(playerLines({ kind: "hidden", accountId: 3 }, false)).toBeNull();
  });

  it("reads the solo lines when asked, falling back to the full lines", () => {
    const overallSolo = line({ winRate: 60 });
    const sameClassSolo = line({ winRate: 70 });
    const stats = loaded({ overallSolo, shipSolo: null, sameClass: line(), sameClassSolo });
    const lines = playerLines(stats, true);
    expect(lines?.overall).toBe(overallSolo);
    expect(lines?.sameClass).toBe(sameClassSolo);
    expect(lines?.ship?.winRate).toBe(50);
    expect(playerLines(stats, false)?.overall.winRate).toBe(50);
    expect(playerLines(stats, false)?.sameClass?.winRate).toBe(50);
  });

  it("drops a ship or class line without battles", () => {
    expect(playerLines(loaded({ ship: line({ battles: 0 }) }), false)?.ship).toBeNull();
    expect(playerLines(loaded({ sameClass: line({ battles: 0 }) }), false)?.sameClass).toBeNull();
    expect(playerLines(loaded({ ship: null }), false)?.ship).toBeNull();
  });
});

describe("awaitsShipStats", () => {
  const pending = loaded({ ship: null, shipSolo: null, shipState: "pending" });

  it("waits for every ship value and the personal rating built from ship stats", () => {
    expect(awaitsShipStats(pending, "ship", "winRate")).toBe(true);
    expect(awaitsShipStats(pending, "ship", null)).toBe(true);
    expect(awaitsShipStats(pending, "class", "winRate")).toBe(true);
    expect(awaitsShipStats(pending, "account", "personalRating")).toBe(true);
  });

  it("shows account values that do not need ship stats", () => {
    expect(awaitsShipStats(pending, "account", "winRate")).toBe(false);
    expect(awaitsShipStats(pending, "account", "battles")).toBe(false);
    expect(awaitsShipStats(pending, "account", null)).toBe(false);
  });

  it("stops waiting once ship stats arrive or are unavailable", () => {
    expect(awaitsShipStats(loaded(), "ship", "winRate")).toBe(false);
    expect(awaitsShipStats(loaded({ shipState: "unavailable" }), "account", "personalRating")).toBe(false);
    expect(awaitsShipStats({ kind: "pending" }, "ship", "winRate")).toBe(false);
  });
});

describe("awaitsKarma", () => {
  const states = { karma: "pending", communityKarma: "ready" } as const;

  it.each([
    ["a score still on its way", "karma", null, true],
    ["a score that landed before the others", "karma", 0, false],
    ["a karma whose answers are all in", "communityKarma", null, false],
    ["any other statistic", "battles", null, false],
  ] as const)("reads %s", (_, kind, value, expected) => {
    expect(awaitsKarma(kind, value, states)).toBe(expected);
  });
});

describe("karmaGap", () => {
  it.each([
    ["karma", "ready", "Wargaming gave no karma"],
    ["karma", "unavailable", "Wargaming did not answer"],
    ["communityKarma", "ready", "Not on wows-karma.com yet"],
    ["communityKarma", "unavailable", "wows-karma.com did not answer"],
    ["battles", "unavailable", undefined],
  ] as const)("says why %s is blank when %s", (kind, state, expected) => {
    expect(karmaGap(kind, { karma: state, communityKarma: state })).toBe(expected);
  });
});

describe("columnValue", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  const lines = {
    overall: line({ battles: 9000 }),
    ship: line({ battles: 40 }),
    sameClass: line({ battles: 700 }),
    karma: 128,
    communityKarma: -3,
    createdAt: Date.UTC(2020, 0, 1) / 1000,
  };

  it("reads each scope from its own line", () => {
    expect(columnValue({ scope: "ship", kind: "battles" }, lines)).toBe(40);
    expect(columnValue({ scope: "class", kind: "battles" }, lines)).toBe(700);
    expect(columnValue({ scope: "account", kind: "battles" }, lines)).toBe(9000);
    expect(columnValue({ scope: "ship", kind: "battles" }, { ...lines, ship: null })).toBeNull();
  });

  it("reads karma from the player and not from a line", () => {
    expect(columnValue({ scope: "account", kind: "karma" }, lines)).toBe(128);
    expect(columnValue({ scope: "account", kind: "communityKarma" }, lines)).toBe(-3);
  });

  it("counts the account age in years up to today", () => {
    vi.useFakeTimers({ now: Date.UTC(2026, 0, 1) });
    expect(columnValue({ scope: "account", kind: "accountAge" }, lines)).toBeCloseTo(6, 2);
    expect(columnValue({ scope: "account", kind: "accountAge" }, { ...lines, createdAt: null })).toBeNull();
  });
});

describe("lineValue", () => {
  const detail: StatDetail = {
    killRatio: 1.5,
    avgPlanes: 3,
    avgSpotting: 21000,
    avgPotential: 900000,
    avgShipsSpotted: 2,
    avgCapture: 12,
    avgDefence: 8,
    mainAccuracy: 31,
    torpedoAccuracy: 7,
    secondaryAccuracy: 24,
    maxDamage: 210000,
    maxFrags: 6,
    maxXp: 3400,
    maxPlanes: 40,
  };

  it.each([
    ["survival", 35],
    ["xp", 1200],
    ["killRatio", 1.5],
    ["planes", 3],
    ["spotting", 21000],
    ["potential", 900000],
    ["shipsSpotted", 2],
    ["capture", 12],
    ["defence", 8],
    ["mainAccuracy", 31],
    ["maxPlanes", 40],
  ] as const)("reads %s from its own field", (kind, value) => {
    expect(lineValue(line({ detail }), kind)).toBe(value);
  });

  it("has no detailed value on a line without detail", () => {
    expect(lineValue(line(), "spotting")).toBeNull();
    expect(lineValue(line(), "maxDamage")).toBeNull();
  });
});

describe("averages", () => {
  it("computes the mean", () => {
    expect(averageOf([{ value: 50, battles: 10 }, { value: 60, battles: 500 }], "mean")).toBe(55);
  });

  it("weights by battles capped at the limit per player", () => {
    expect(WEIGHT_CAP).toBe(40);
    const samples = [
      { value: 40, battles: 10 },
      { value: 60, battles: 1000 },
    ];
    expect(averageOf(samples, "weighted")).toBe(56);
    expect(averageOf([{ value: 50, battles: 0 }], "weighted")).toBeNull();
  });

  it("takes the median of odd and even counts", () => {
    expect(median([70, 40, 50])).toBe(50);
    expect(median([40, 70, 50, 60])).toBe(55);
    expect(median([])).toBeNull();
  });

  it("has no average without samples", () => {
    expect(averageOf([], "mean")).toBeNull();
    expect(averageOf([], "median")).toBeNull();
  });

  it("names each method", () => {
    expect(averageName("mean")).toBe("Mean");
    expect(averageName("median")).toBe("Median");
  });
});

describe("summarizeTeam", () => {
  const players = [
    player(loaded({ overall: line({ winRate: 50, battles: 1000, personalRating: 1100 }), ship: line({ winRate: 40, battles: 10, personalRating: 1000 }) })),
    player(loaded({ overall: line({ winRate: 60, battles: 3000, personalRating: 1700 }), ship: line({ winRate: 60, battles: 1000, personalRating: 2000 }) })),
    player(loaded({ overall: line({ winRate: 55, battles: 2000, personalRating: 1500 }), ship: null })),
    player({ kind: "bot" }),
    player({ kind: "pending" }),
  ];

  it("averages loaded players by the mean", () => {
    const summary = summarizeTeam(players, "mean", false);
    expect(summary.personalRating).toBe(1500);
    expect(summary.shipWinRate).toBe(50);
    expect(summary.accountPersonalRating).toBe(1433.3333333333333);
    expect(summary.accountWinRate).toBe(55);
    expect(summary.battles).toBe(2000);
    expect(summary.withStats).toBe(3);
    expect(summary.total).toBe(5);
    expect(coverageLabel(summary)).toBe("3 of 5 with stats");
  });

  it("weights win rates and rating but keeps the battle count a mean", () => {
    const summary = summarizeTeam(players, "weighted", false);
    expect(summary.shipWinRate).toBe(56);
    expect(summary.personalRating).toBe(1800);
    expect(summary.accountWinRate).toBe(55);
    expect(summary.battles).toBe(2000);
  });

  it("takes medians", () => {
    const summary = summarizeTeam(players, "median", false);
    expect(summary.accountPersonalRating).toBe(1500);
    expect(summary.accountWinRate).toBe(55);
    expect(summary.shipWinRate).toBe(50);
    expect(summary.battles).toBe(2000);
  });

  it("reads solo lines when solo statistics are on", () => {
    const solo = [player(loaded({ overall: line({ winRate: 50 }), overallSolo: line({ winRate: 70 }) }))];
    expect(summarizeTeam(solo, "mean", true).accountWinRate).toBe(70);
    expect(summarizeTeam(solo, "mean", false).accountWinRate).toBe(50);
  });

  it("is empty for a team without stats", () => {
    const summary = summarizeTeam([player({ kind: "pending" })], "mean", false);
    expect(summary.personalRating).toBeNull();
    expect(summary.shipWinRate).toBeNull();
    expect(summary.accountPersonalRating).toBeNull();
    expect(summary.accountWinRate).toBeNull();
    expect(summary.battles).toBeNull();
    expect(coverageLabel(summary)).toBe("0 of 1 with stats");
  });
});

describe("mode-aware columns and labels", () => {
  const chosen = [
    "ship.battles",
    "ship.personalRating",
    "ship.damage",
    "ship.capture",
    "ship.defence",
    "account.personalRating",
    "account.xp",
    "account.karma",
  ];
  const shown = (mode: StatMode) =>
    columnGroups(chosen, absentKinds({ mode, fallback: false })).flatMap((group) => group.columns.map((column) => column.id));

  it.each<[StatMode, string[]]>([
    ["random", []],
    ["ranked", ["ship.capture", "ship.defence"]],
    ["clan", []],
    ["coop", ["ship.personalRating", "account.personalRating"]],
    [
      "operations",
      ["ship.personalRating", "ship.damage", "ship.capture", "ship.defence", "account.personalRating"],
    ],
  ])("leaves out of a %s battle only the columns the game keeps nothing for", (mode, leftOut) => {
    expect(shown(mode)).toEqual(chosen.filter((id) => !leftOut.includes(id)));
  });

  it("says which chosen statistics a battle leaves out, each once", () => {
    expect(leftOutNote([...chosen, "account.capture"], { mode: "ranked", fallback: false })).toBe(
      "Wargaming keeps no average capture points or average defence points for ranked battles, so this battle leaves that out.",
    );
    expect(leftOutNote(["ship.personalRating", "account.personalRating"], { mode: "coop", fallback: false })).toBe(
      "Wargaming keeps no personal rating for co-op battles, so this battle leaves that out.",
    );
    expect(leftOutNote(chosen, { mode: "random", fallback: true })).toBeNull();
  });

  it("adds the mode and the solo split to spoken column names", () => {
    expect(labelSuffix(null, false)).toBe("");
    expect(labelSuffix("Co-op", true)).toBe(", Co-op, solo");
  });

  it("titles the sheet splits after the mode", () => {
    expect(sheetSplits("random").map((split) => split.title)).toEqual([
      "All random battles",
      "Random battles played without a division",
      "Random battles in a two-player division",
      "Random battles in a three-player division",
    ]);
    expect(sheetSplits("coop")[0]?.title).toBe("All co-op battles");
  });

  it("offers only the splits a mode keeps", () => {
    expect(sheetSplits("operations").map((split) => split.name)).toEqual(["All", "Solo"]);
    expect(sheetSplits("clan").map((split) => split.title)).toEqual(["All clan battles"]);
    expect(hasSoloSplit("random")).toBe(true);
    expect(hasSoloSplit("operations")).toBe(true);
    expect(hasSoloSplit("clan")).toBe(false);
  });

  it("explains only the splits the sheet shows", () => {
    expect(splitNote("ranked")).toContain("Div 2 and Div 3");
    expect(splitNote("operations")).toBe("Solo leaves out battles played in a division.");
    expect(splitNote("clan")).toBeNull();
  });
});
