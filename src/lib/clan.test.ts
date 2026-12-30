import { describe, expect, it } from "vitest";
import { dateLabel, daysAgo, sortMembers, summarizeClan, withRatings } from "./clan";
import type { ClanMember, ClanReport, StatLine } from "./types";

function line(change: Partial<StatLine> = {}): StatLine {
  return {
    battles: 100,
    wins: 50,
    winRate: 50,
    avgDamage: 40000,
    avgFrags: 1,
    avgXp: 1200,
    survivalRate: 35,
    personalRating: null,
    detail: null,
    ...change,
  };
}

function member(name: string, change: Partial<ClanMember> = {}): ClanMember {
  return {
    accountId: 1,
    name,
    role: "private",
    joinedAt: 0,
    lastBattleAt: null,
    overall: line(),
    hidden: false,
    ratingState: "pending",
    ...change,
  };
}

const names = (members: readonly ClanMember[]) => members.map((entry) => entry.name);

describe("sortMembers", () => {
  it("lists members by role and then by name", () => {
    const members = [
      member("zebra"),
      member("Line", { role: "officer" }),
      member("Apple"),
      member("Recruiter", { role: "recruitmentOfficer" }),
      member("Leader", { role: "commander" }),
      member("Commissioned", { role: "commissionedOfficer" }),
      member("Deputy", { role: "executiveOfficer" }),
    ];
    expect(names(sortMembers(members, null))).toEqual([
      "Leader",
      "Deputy",
      "Recruiter",
      "Commissioned",
      "Line",
      "Apple",
      "zebra",
    ]);
  });

  it("keeps members without a value last, in role order, in both directions", () => {
    const members = [
      member("Hidden", { overall: null, hidden: true }),
      member("High", { overall: line({ battles: 400, winRate: 60 }), lastBattleAt: 900 }),
      member("Leader without battles", { role: "commander", overall: line({ battles: 0, winRate: null }) }),
      member("Low", { overall: line({ winRate: 45 }), lastBattleAt: 100 }),
    ];
    const without = ["Leader without battles", "Hidden"];
    for (const column of ["battles", "winRate", "lastBattle"]) {
      expect(names(sortMembers(members, { column, descending: false }))).toEqual(["Low", "High", ...without]);
      expect(names(sortMembers(members, { column, descending: true }))).toEqual(["High", "Low", ...without]);
    }
  });
});

describe("withRatings", () => {
  const report: ClanReport = {
    id: 7,
    region: "eu",
    tag: "RAIN",
    name: "Rain",
    description: "",
    leaderName: "First",
    createdAt: 0,
    members: [member("First", { accountId: 11 }), member("Second", { accountId: 12 }), member("Third", { accountId: 13 })],
  };

  it("fills in the members rated so far and leaves the others waiting", () => {
    const { members } = withRatings(report, { clanId: 7, ratings: { "11": 1800, "12": null } });
    expect(members.map((entry) => [entry.overall?.personalRating, entry.ratingState])).toEqual([
      [1800, "ready"],
      [null, "unavailable"],
      [null, "pending"],
    ]);
  });

  it("ignores ratings meant for another clan", () => {
    expect(withRatings(report, { clanId: 8, ratings: { "11": 1800 } })).toEqual(report);
  });
});

describe("summarizeClan", () => {
  const members = [
    member("Few", { overall: line({ battles: 10, winRate: 40, personalRating: 1000 }), ratingState: "ready" }),
    member("Many", { overall: line({ battles: 1000, winRate: 60, personalRating: 2000 }), ratingState: "ready" }),
    member("Waiting", { overall: line({ battles: 400, winRate: 56 }) }),
    member("Hidden", { overall: null, hidden: true, ratingState: "unavailable" }),
    member("Recruit", { overall: line({ battles: 0, winRate: null }), ratingState: "unavailable" }),
  ];

  it.each([
    ["mean", { winRate: 52, personalRating: 1500, battles: 470 }],
    ["weighted", { winRate: (40 * 10 + 60 * 40 + 56 * 40) / 90, personalRating: 1800, battles: 470 }],
    ["median", { winRate: 56, personalRating: 1500, battles: 400 }],
  ] as const)("averages the members with a value by the %s", (method, expected) => {
    expect(summarizeClan(members, method).averages).toMatchObject(expected);
  });

  it("counts who has statistics and who is rated so far", () => {
    expect(summarizeClan(members, "mean")).toMatchObject({ withStats: 3, rated: 2, total: 5 });
  });
});

describe("daysAgo", () => {
  const DAY = 86_400;
  const now = 2_000_000_000;

  it.each([
    [0, "Today"],
    [DAY - 1, "Today"],
    [DAY, "1 d ago"],
    [60 * DAY, "60 d ago"],
    [61 * DAY, "2 mo ago"],
    [729 * DAY, "23 mo ago"],
    [730 * DAY, "2 y ago"],
    [-DAY, "Today"],
  ])("calls %s seconds ago %s", (elapsed, label) => {
    expect(daysAgo(now - elapsed, now)).toBe(label);
  });

  it("has no label for a member who never played", () => {
    expect(daysAgo(null, now)).toBeNull();
  });
});

describe("dateLabel", () => {
  it("writes the day in words from a time in seconds", () => {
    expect(dateLabel(new Date(2026, 2, 4, 12).getTime() / 1000)).toBe("4 Mar 2026");
  });
});
