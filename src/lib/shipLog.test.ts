import { describe, expect, it } from "vitest";
import { MINUS } from "./format";
import {
  accuracy,
  averageRows,
  countLabel,
  entryFate,
  entryPlace,
  entryResult,
  entryTime,
  entryTitle,
  perBattle,
  sessionChange,
  setThisSession,
  share,
  sheetFor,
  weaponRows,
} from "./shipLog";
import type { LogEntry, ShipLog, ShipSheet, StatDetail, StatLine, StatMode, WeaponKind, WeaponRecord } from "./types";

const MORNING = new Date(2026, 2, 4, 9, 5).toISOString();
const UNUSED: WeaponRecord = { shots: null, hits: null, frags: 0, bestFrags: 0 };
const WEAPONS: Record<WeaponKind, WeaponRecord> = {
  main: UNUSED,
  secondary: UNUSED,
  torpedoes: UNUSED,
  aircraft: UNUSED,
  ramming: UNUSED,
};

const NO_DETAIL: StatDetail = {
  killRatio: null,
  avgPlanes: null,
  avgSpotting: null,
  avgPotential: null,
  avgShipsSpotted: null,
  avgCapture: null,
  avgDefence: null,
  mainAccuracy: null,
  torpedoAccuracy: null,
  secondaryAccuracy: null,
  maxDamage: null,
  maxFrags: null,
  maxXp: null,
  maxPlanes: null,
};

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

function sheet(change: Partial<ShipSheet> = {}): ShipSheet {
  return {
    mode: "random",
    lines: { all: null, solo: null, div2: null, div3: null },
    account: null,
    record: {
      wins: 0,
      losses: 0,
      draws: 0,
      survived: 0,
      survivedWins: 0,
      distance: null,
      maxDamage: null,
      maxFrags: null,
      maxXp: null,
      maxPlanes: null,
      maxSpotting: null,
      maxPotential: null,
      maxShipsSpotted: null,
      weapons: WEAPONS,
    },
    accountBests: {
      maxDamage: null,
      maxFrags: null,
      maxXp: null,
      maxPlanes: null,
      maxSpotting: null,
      maxPotential: null,
      maxShipsSpotted: null,
    },
    sessionStart: null,
    session: null,
    entries: [],
    ...change,
  };
}

function entry(change: Partial<LogEntry> = {}): LogEntry {
  return {
    id: "1",
    at: MORNING,
    map: "38_Canada",
    battles: 1,
    wins: 1,
    draws: 0,
    survived: 1,
    damage: 90000,
    frags: 2,
    planes: 5,
    xp: 1800,
    personalRating: null,
    ratingAfter: null,
    thisSession: true,
    ...change,
  };
}

describe("sheetFor", () => {
  const log = (modes: StatMode[]): ShipLog => ({
    state: { kind: "ready" },
    count: { kind: "playing" },
    playerName: "Captain",
    ship: null,
    mode: modes[0] ?? "random",
    expected: null,
    sheets: modes.map((mode) => sheet({ mode })),
  });

  it("opens on the battle being played and follows the chosen mode", () => {
    expect(sheetFor({ ...log(["random", "ranked"]), mode: "ranked" }, null)?.mode).toBe("ranked");
    expect(sheetFor(log(["random", "ranked"]), "ranked")?.mode).toBe("ranked");
  });

  it("still shows a sheet when the next ship has none for the chosen mode", () => {
    expect(sheetFor({ ...log(["random", "coop"]), mode: "coop" }, "ranked")?.mode).toBe("coop");
    expect(sheetFor(log([]), "ranked")).toBeNull();
  });
});

describe("sessionChange", () => {
  it.each([
    ["a gain", { winRate: 52.5 }, "winRate", { text: "+2.5%", effect: "better" }],
    ["a loss", { avgDamage: 38500 }, "damage", { text: `${MINUS}1\u2009500`, effect: "worse" }],
    ["a change too small to show", { winRate: 50.04 }, "winRate", { text: "0.0%", effect: "same" }],
    ["more battles as neither good nor bad", { battles: 103 }, "battles", { text: "+3", effect: "same" }],
  ] as const)("reads %s", (_, now, kind, change) => {
    expect(sessionChange(kind, sheet({ lines: { all: line(now), solo: null, div2: null, div3: null }, sessionStart: line() }))).toEqual(
      change,
    );
  });

  it("has nothing to compare before a session or for a missing statistic", () => {
    const lines = { all: line(), solo: null, div2: null, div3: null };
    expect(sessionChange("winRate", sheet({ lines }))).toBeNull();
    expect(sessionChange("damage", sheet({ lines, sessionStart: line({ avgDamage: null }) }))).toBeNull();
  });
});

describe("entry labels", () => {
  it.each([
    ["a win afloat", {}, ["Shatter", "Win", "Survived"]],
    ["a loss on an unknown map", { map: null, wins: 0, survived: 0 }, ["–", "Loss", "Sunk"]],
    ["a draw", { wins: 0, draws: 1 }, ["Shatter", "Draw", "Survived"]],
    ["several battles as counts", { map: null, battles: 3, wins: 2, survived: 0 }, ["3 battles", "2 won", "0 survived"]],
  ])("read %s", (_, change, labels) => {
    const read = entry(change);
    expect([entryPlace(read), entryResult(read), entryFate(read)]).toEqual(labels);
  });

  it("show the clock this session and the date before it, with both in the title", () => {
    expect(entryTime(entry())).toBe("09:05");
    expect(entryTime(entry({ thisSession: false }))).toBe("4 Mar");
    expect(entryTitle(entry())).toBe("4 Mar, 09:05");
  });

  it("share a total over the battles it covers", () => {
    expect(perBattle(entry({ battles: 4 }), 120000)).toBe(30000);
    expect(perBattle(entry(), 90000)).toBe(90000);
  });
});

describe("setThisSession", () => {
  const after = (entries: readonly LogEntry[], maxDamage: number | null, before: number | null = null) => {
    const base = sheet();
    const sessionStart = line({ detail: { ...NO_DETAIL, maxDamage: before } });
    return { ...base, entries: [...entries], record: { ...base.record, maxDamage }, sessionStart };
  };

  it.each([
    ["the battle that set it", [entry({ damage: 210000 })], 210000, 180000, true],
    ["a battle that only equalled it", [entry({ damage: 210000 })], 210000, 210000, false],
    ["only lower battles", [entry({ damage: 209999 })], 210000, 180000, false],
    ["a matching battle from before", [entry({ damage: 210000, thisSession: false })], 210000, 180000, false],
    ["a total over several battles", [entry({ damage: 250000, battles: 3 })], 210000, 180000, false],
    ["a battle whose damage is not recorded", [entry({ damage: null })], 210000, 180000, false],
    ["no record yet", [entry({ damage: 0 })], 0, null, false],
    ["an unknown record", [entry()], null, null, false],
  ] as const)("judges a damage record against %s", (_, entries, best, before, fresh) => {
    expect(setThisSession(after(entries, best, before), "damage")).toBe(fresh);
  });

  it("judges each record by its own statistic", () => {
    const base = sheet();
    const first = { ...base, entries: [entry({ frags: 5 })], record: { ...base.record, maxFrags: 5, maxPlanes: 9 } };
    expect(setThisSession(first, "frags")).toBe(true);
    expect(setThisSession(first, "planes")).toBe(false);
  });
});

describe("countLabel", () => {
  it.each([
    [{ kind: "playing" }, "In battle. The numbers update when Wargaming has counted it."],
    [{ kind: "counting" }, "Waiting for Wargaming to count your last battle"],
    [
      { kind: "late", checkedAt: MORNING },
      "Wargaming had not counted your last battle at 09:05. Crowsnest looks again after the next one.",
    ],
    [{ kind: "current", at: MORNING }, "Up to date at 09:05"],
  ] as const)("explains %o", (count, label) => {
    expect(countLabel(count)).toBe(label);
  });
});

describe("weapons", () => {
  it("lists only the weapons that fired or sank a ship", () => {
    const rows = weaponRows({
      ...WEAPONS,
      ramming: { ...UNUSED, frags: 1, bestFrags: 1 },
      main: { shots: 900, hits: 270, frags: 12, bestFrags: 3 },
      torpedoes: { shots: 0, hits: 0, frags: 0, bestFrags: 0 },
    });
    expect(rows.map((row) => [row.name, row.frags])).toEqual([
      ["Main battery", 12],
      ["Ramming", 1],
    ]);
  });

  it("has an accuracy only for a weapon that fired", () => {
    expect(accuracy({ ...UNUSED, shots: 900, hits: 270 })).toBe(30);
    expect(accuracy({ ...UNUSED, shots: 0, hits: 0 })).toBeNull();
    expect(accuracy(UNUSED)).toBeNull();
  });
});

describe("the tables of a ship", () => {
  it("leave out averages the mode does not record", () => {
    const rows = averageRows(line({ avgDamage: null, avgFrags: null }));
    expect(rows).toContain("winRate");
    expect(rows).not.toContain("damage");
    expect(rows).not.toContain("spotting");
  });

  it("show no share of no battles", () => {
    expect(share(3, 12)).toBe(25);
    expect(share(0, 0)).toBeNull();
  });
});
