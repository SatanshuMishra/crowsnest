import type { ExpectedStats, Player, Ship, StatLine } from "./types";

function tenths(value: number): number {
  return Math.round(value * 10) / 10;
}

function line(battles: number, winRate: number, avgDamage: number, personalRating: number): StatLine {
  const skill = personalRating / 1200;
  const spread = (battles % 13) / 13;
  return {
    battles: Math.round(battles),
    wins: Math.round((battles * winRate) / 100),
    winRate: tenths(winRate),
    avgDamage,
    avgFrags: Math.round((0.35 + skill * 0.55) * 100) / 100,
    avgXp: Math.round(700 + winRate * 15),
    survivalRate: Math.round(20 + winRate * 0.35),
    personalRating,
    detail: {
      killRatio: Math.round((0.5 + skill * 0.8) * 100) / 100,
      avgPlanes: tenths(1.2 + spread * 4),
      avgSpotting: Math.round(avgDamage * (0.18 + spread * 0.25)),
      avgPotential: Math.round(avgDamage * (9 + spread * 5)),
      avgShipsSpotted: tenths(0.9 + spread * 1.6),
      avgCapture: tenths(4 + spread * 14),
      avgDefence: tenths(3 + skill * 4),
      mainAccuracy: tenths(24 + skill * 5),
      torpedoAccuracy: tenths(4.5 + spread * 5),
      secondaryAccuracy: tenths(17 + spread * 9),
      maxDamage: Math.round(avgDamage * (2.3 + Math.min(battles, 9000) / 9000)),
      maxFrags: 4 + Math.round(Math.min(battles, 9000) / 2400),
      maxXp: Math.round(1900 + skill * 500 + Math.min(battles, 9000) / 9),
      maxPlanes: Math.round(14 + spread * 40),
    },
  };
}

interface SampleSpec {
  name: string;
  relation: Player["relation"];
  clanTag: string | null;
  division: number | null;
  ship: Ship;
  expectedDamage: number;
  shipLine: StatLine;
  accountLine: StatLine;
}

function between(ship: StatLine, account: StatLine): StatLine {
  const share = (a: number, b: number) => a * 0.4 + b * 0.6;
  return line(
    Math.round(account.battles * 0.38),
    share(ship.winRate ?? 0, account.winRate ?? 0),
    Math.round(share(ship.avgDamage ?? 0, account.avgDamage ?? 0)),
    Math.round(share(ship.personalRating ?? 0, account.personalRating ?? 0)),
  );
}

function player(spec: SampleSpec, accountId: number): Player {
  const expected: ExpectedStats = { damage: spec.expectedDamage, frags: 0.9, winRate: 50 };
  return {
    name: spec.name,
    relation: spec.relation,
    clanTag: spec.clanTag,
    clanId: null,
    ship: spec.ship,
    shipId: spec.ship.id,
    expected,
    division: spec.division,
    stats: {
      kind: "loaded",
      accountId,
      overall: spec.accountLine,
      overallSolo: null,
      overallDiv2: null,
      overallDiv3: null,
      ship: spec.shipLine,
      shipSolo: null,
      shipDiv2: null,
      shipDiv3: null,
      sameClass: between(spec.shipLine, spec.accountLine),
      sameClassSolo: null,
      shipState: "ready",
      createdAt: Math.round(Date.now() / 1000) - (((accountId * 5) % 7) + 4) * 31_556_952,
      karma: Math.round(spec.accountLine.battles / 60),
      communityKarma: ((accountId * 5) % 9) - 2,
    },
  };
}

function ship(id: number, name: string, shipClass: Ship["class"], nation: string): Ship {
  return { id, name, tier: 10, class: shipClass, nation, isPremium: false, isSpecial: false };
}

const SPECS: readonly SampleSpec[] = [
  {
    name: "Kestrel_7",
    relation: "me",
    clanTag: "RAIN",
    division: 1,
    ship: ship(1, "Des Moines", "cruiser", "usa"),
    expectedDamage: 60000,
    shipLine: line(412, 48.2, 98400, 1980),
    accountLine: line(8240, 55.3, 61200, 1480),
  },
  {
    name: "BlueHeron",
    relation: "ally",
    clanTag: "NAVY",
    division: null,
    ship: ship(2, "Shimakaze", "destroyer", "japan"),
    expectedDamage: 45000,
    shipLine: line(230, 61, 52700, 1180),
    accountLine: line(5120, 46.1, 38900, 820),
  },
  {
    name: "Tidewalker",
    relation: "ally",
    clanTag: null,
    division: null,
    ship: ship(3, "Yamato", "battleship", "japan"),
    expectedDamage: 95000,
    shipLine: line(640, 53, 79800, 2610),
    accountLine: line(12480, 61.4, 70300, 2160),
  },
  {
    name: "salt_and_iron",
    relation: "ally",
    clanTag: "ANCR",
    division: null,
    ship: ship(4, "Hindenburg", "cruiser", "germany"),
    expectedDamage: 72000,
    shipLine: line(188, 58.1, 88100, 640),
    accountLine: line(3960, 50.6, 47800, 1130),
  },
  {
    name: "Corvid",
    relation: "ally",
    clanTag: "RAIN",
    division: 1,
    ship: ship(5, "Gearing", "destroyer", "usa"),
    expectedDamage: 52000,
    shipLine: line(355, 44, 39000, 1620),
    accountLine: line(6710, 52.6, 41500, 1290),
  },
];

export const SAMPLE_TEAM: readonly Player[] = SPECS.map((spec, index) => player(spec, index + 1));

const MORE_SPECS: readonly SampleSpec[] = [
  {
    name: "Mossback",
    relation: "ally",
    clanTag: "TIDE",
    division: null,
    ship: ship(6, "Montana", "battleship", "usa"),
    expectedDamage: 90000,
    shipLine: line(518, 51.4, 84600, 1410),
    accountLine: line(9320, 49.8, 57400, 1060),
  },
  {
    name: "Halcyon",
    relation: "ally",
    clanTag: null,
    division: null,
    ship: ship(7, "Kleber", "destroyer", "france"),
    expectedDamage: 48000,
    shipLine: line(94, 55.9, 54800, 1570),
    accountLine: line(2180, 53.1, 46300, 1340),
  },
];

export const SAMPLE_ROWS: readonly Player[] = [...SPECS, ...MORE_SPECS].map((spec, index) => player(spec, index + 1));
