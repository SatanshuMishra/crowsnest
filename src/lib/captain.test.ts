import { describe, expect, it } from "vitest";
import {
  FAILED_LOADOUT,
  LOADING_LOADOUT,
  MAX_POINTS,
  NO_IMPACTS,
  buildFor,
  cacheByKey,
  captainView,
  cardFor,
  cardTop,
  conditionSentence,
  fittedLabel,
  flatNeighbour,
  flatTabStop,
  flownLabel,
  formatImpact,
  gridColumns,
  gridFor,
  impactHeading,
  impactsFor,
  learnedSkills,
  learnedStatus,
  loadoutCard,
  neighbour,
  pointsSpent,
  showsCaptainBuild,
  signalLabel,
  signalTiles,
  skillCard,
  skillImpacts,
  skillInitials,
  skillLabel,
  skillRows,
  skillTileKey,
  spentLabel,
  spokenEffect,
  tabStop,
  upgradeLabel,
  upgradeTiles,
  visibleLines,
} from "./captain";
import { MISSING, THIN_SPACE } from "./format";
import type {
  CaptainImpacts,
  CaptainReport,
  ImpactLine,
  ImpactUnit,
  LoadoutItem,
  ShipLoadout,
  SkillCatalog,
  SkillGrid,
  SkillImpact,
  SkillSlot,
} from "./types";

function slot(id: number, name: string, cost: number, column: number): SkillSlot {
  return { id, name, description: null, cost, column, icon: null };
}

const CRUISER: SkillGrid = {
  shipClass: "cruiser",
  skills: [
    slot(13, "Consumable Specialist", 1, 3),
    slot(3, "Grease the Gears", 1, 1),
    slot(8, "Demolition Expert", 2, 1),
    slot(27, "Focus Fire Training", 2, 6),
    slot(17, "Superintendent", 3, 5),
    slot(23, "Adrenaline Rush", 3, 3),
    slot(12, "Concealment Expert", 4, 5),
  ],
};

const DESTROYER: SkillGrid = {
  shipClass: "destroyer",
  skills: [slot(1, "Preventive Maintenance", 1, 1), slot(9, "Main Battery and AA Specialist", 2, 2)],
};

const CATALOG: SkillCatalog = { build: 13699633, grids: [DESTROYER, CRUISER] };

function report(players: CaptainReport["players"]): CaptainReport {
  return { battleId: "battle-1", build: 13699633, players };
}

describe("gridFor", () => {
  it("finds the grid of the ship class", () => {
    expect(gridFor(CATALOG, "cruiser")).toBe(CRUISER);
    expect(gridFor(CATALOG, "destroyer")).toBe(DESTROYER);
  });

  it("has no grid for a class the catalog leaves out or an unknown ship", () => {
    expect(gridFor(CATALOG, "submarine")).toBeNull();
    expect(gridFor(CATALOG, "unknown")).toBeNull();
  });
});

describe("skillRows", () => {
  it("makes four rows by cost, each in column order", () => {
    const rows = skillRows(CRUISER);
    expect(rows.map((row) => row.cost)).toEqual([1, 2, 3, 4]);
    expect(rows.map((row) => row.skills.map((skill) => skill.id))).toEqual([[3, 13], [8, 27], [23, 17], [12]]);
  });

  it("keeps a cost with no skills as an empty row", () => {
    const rows = skillRows(DESTROYER);
    expect(rows.map((row) => row.skills.length)).toEqual([1, 1, 0, 0]);
  });

  it("leaves the grid it was given in its original order", () => {
    skillRows(CRUISER);
    expect(CRUISER.skills.map((skill) => skill.id)).toEqual([13, 3, 8, 27, 17, 23, 12]);
  });
});

describe("gridColumns", () => {
  it("spans the widest column any skill sits in", () => {
    expect(gridColumns(CRUISER)).toBe(6);
    expect(gridColumns(DESTROYER)).toBe(2);
  });

  it("keeps one column for an empty grid", () => {
    expect(gridColumns({ shipClass: "submarine", skills: [] })).toBe(1);
  });
});

describe("learnedSkills", () => {
  it("lists learned skills by cost, then column", () => {
    const learned = learnedSkills(CRUISER, [12, 17, 27, 3, 23, 13]);
    expect(learned.map((skill) => skill.id)).toEqual([3, 13, 27, 23, 17, 12]);
  });

  it("drops ids the grid does not hold", () => {
    expect(learnedSkills(CRUISER, [3, 999]).map((skill) => skill.id)).toEqual([3]);
  });
});

describe("pointsSpent", () => {
  it("adds up the cost of every learned skill", () => {
    expect(pointsSpent(learnedSkills(CRUISER, [3, 8, 12, 17, 23, 27]))).toBe(1 + 2 + 4 + 3 + 3 + 2);
    expect(pointsSpent([])).toBe(0);
  });

  it("reads a full build against the 21 points a captain has", () => {
    expect(MAX_POINTS).toBe(21);
    expect(spentLabel(15)).toBe("15 of 21 points");
  });
});

describe("buildFor", () => {
  it("returns the player build from a report of the battle shown", () => {
    const build = buildFor(report({ Kestrel_7: { kind: "learned", skills: [3] } }), "battle-1", "Kestrel_7");
    expect(build).toEqual({ kind: "learned", skills: [3] });
  });

  it("ignores a report from another battle", () => {
    expect(buildFor(report({ Kestrel_7: { kind: "learned", skills: [3] } }), "battle-2", "Kestrel_7")).toBeNull();
  });

  it("treats a player the report does not name as unmatched", () => {
    expect(buildFor(report({}), "battle-1", "Kestrel_7")).toEqual({ kind: "unknown" });
    expect(buildFor(report({}), "battle-1", "constructor")).toEqual({ kind: "unknown" });
  });
});

describe("showsCaptainBuild", () => {
  it("shows the captain build of you and your teammates, never of an enemy", () => {
    expect(showsCaptainBuild("me")).toBe(true);
    expect(showsCaptainBuild("ally")).toBe(true);
    expect(showsCaptainBuild("enemy")).toBe(false);
  });
});

describe("captainView", () => {
  it("passes on a build with no skills to show", () => {
    expect(captainView({ kind: "unknown" }, "cruiser", null)).toEqual({ kind: "unknown" });
  });

  it("shows a learned build on the grid of the ship class", () => {
    const view = captainView({ kind: "learned", skills: [12, 3] }, "cruiser", CATALOG);
    expect(view.kind === "learned" && view.grid).toBe(CRUISER);
    expect(view.kind === "learned" && view.learned.map((skill) => skill.id)).toEqual([3, 12]);
  });

  it("cannot show a learned build without a grid for the class", () => {
    expect(captainView({ kind: "learned", skills: [3] }, "submarine", CATALOG)).toEqual({ kind: "noGrid" });
    expect(captainView({ kind: "learned", skills: [3] }, "cruiser", null)).toEqual({ kind: "noGrid" });
  });
});

describe("skill labels", () => {
  it("names the skill, its cost and whether it is learned", () => {
    expect(skillLabel(slot(3, "Grease the Gears", 1, 1), true)).toBe("Grease the Gears, 1 point, learned");
    expect(skillLabel(slot(12, "Concealment Expert", 4, 5), false)).toBe("Concealment Expert, 4 points, not learned");
  });

  it("abbreviates a skill to the initials of its capitalised words", () => {
    expect(skillInitials("Grease the Gears")).toBe("GG");
    expect(skillInitials("Heavy HE and SAP Shells")).toBe("HH");
    expect(skillInitials("Superintendent")).toBe("S");
    expect(skillInitials("last stand")).toBe("LS");
  });
});

describe("cacheByKey", () => {
  it("loads each key once", async () => {
    const loads: number[] = [];
    const load = cacheByKey(async (key: number) => {
      loads.push(key);
      return `catalog ${key}`;
    });
    expect(await load(1)).toBe("catalog 1");
    expect(await load(1)).toBe("catalog 1");
    expect(await load(2)).toBe("catalog 2");
    expect(loads).toEqual([1, 2]);
  });

  it("forgets a failed load so the next call tries again", async () => {
    let attempts = 0;
    const load = cacheByKey(async (key: number) => {
      attempts += 1;
      if (attempts === 1) {
        throw new Error("The game files could not be read.");
      }
      return key;
    });
    await expect(load(7)).rejects.toThrow("The game files could not be read.");
    expect(await load(7)).toBe(7);
    expect(attempts).toBe(2);
  });
});

function line(label: string, before: number, after: number, unit: ImpactUnit, effect: ImpactLine["effect"]): ImpactLine {
  return { label, before, after, unit, effect };
}

const BRISK: SkillImpact = {
  id: 13,
  lines: [line("Speed", 32.5, 33.8, "knots", "better")],
  condition: "undetected",
};

function item(key: string, name: string, effects: string[], lines: ImpactLine[] = []): LoadoutItem {
  return { key, name, effects, lines };
}

const STEERING = item("PCM025", "Steering Gears Modification 1", ["-20% Rudder shift time"]);
const CONCEALMENT = item(
  "PCM027",
  "Concealment System Modification 1",
  ["-10% Ship detectability range", "-10% Squadron detectability range"],
  [line("Surface detection", 11.3, 10.2, "kilometres", "better")],
);
const SIERRA_MIKE = item("PCEF005", "Sierra Mike", ["+5% Ship speed"], [line("Speed", 32.5, 34.1, "knots", "better")]);
const ICONS: Record<string, string> = { PCM027: "data:image/png;base64,AAAA", PCEF005: "data:image/png;base64,BBBB" };

function loadout(change: Partial<ShipLoadout> = {}): ShipLoadout {
  return { skills: [BRISK], upgrades: [STEERING, null, CONCEALMENT], signals: [SIERRA_MIKE], ...change };
}

function impacts(players: CaptainImpacts["players"]): CaptainImpacts {
  return { battleId: "battle-1", players, icons: ICONS };
}

const LOADED = impactsFor(impacts({ Kestrel_7: loadout() }), "battle-1", "Kestrel_7");

describe("impactsFor", () => {
  it("reads the skills, upgrades and signals of the player shown", () => {
    expect(LOADED.kind).toBe("loaded");
    expect(skillImpacts(LOADED).get(13)).toBe(BRISK);
    expect(LOADED.kind === "loaded" && LOADED.upgrades.map((tile) => tile.label)).toEqual([
      "Steering Gears Modification 1, slot 1",
      "Slot 2, nothing equipped",
      "Concealment System Modification 1, slot 3",
    ]);
    expect(LOADED.kind === "loaded" && LOADED.signals.map((tile) => tile.label)).toEqual(["Sierra Mike, signal"]);
  });

  it("shows neither block for another battle or a player the response leaves out", () => {
    expect(impactsFor(impacts({ Kestrel_7: loadout() }), "battle-2", "Kestrel_7")).toEqual({ kind: "absent" });
    expect(impactsFor(impacts({}), "battle-1", "Kestrel_7")).toEqual({ kind: "absent" });
    expect(impactsFor(impacts({}), "battle-1", "constructor")).toEqual({ kind: "absent" });
  });

  it("keeps empty lists for a player the response lists with nothing fitted or flown", () => {
    const view = impactsFor(impacts({ Kestrel_7: loadout({ skills: [], upgrades: [], signals: [] }) }), "battle-1", "Kestrel_7");
    expect(view.kind === "loaded" && [view.skills.size, view.upgrades.length, view.signals.length]).toEqual([0, 0, 0]);
  });
});

describe("skillImpacts", () => {
  it("has no skill values until the loadout is read or when it could not be", () => {
    expect(skillImpacts(LOADING_LOADOUT)).toBe(NO_IMPACTS);
    expect(skillImpacts(FAILED_LOADOUT)).toBe(NO_IMPACTS);
    expect(skillImpacts({ kind: "absent" })).toBe(NO_IMPACTS);
  });
});

describe("upgradeTiles", () => {
  const tiles = upgradeTiles(loadout().upgrades, ICONS);

  it("keeps the slot order and numbers the slots from one", () => {
    expect(tiles.map((tile) => tile.key)).toEqual(["upgrade-0", "upgrade-1", "upgrade-2"]);
    expect(tiles.map((tile) => tile.side)).toEqual(["Slot 1", "Slot 2", "Slot 3"]);
    expect(tiles.map((tile) => tile.item)).toEqual([STEERING, null, CONCEALMENT]);
  });

  it("takes each icon by item key, with none for an item the icons leave out or an empty slot", () => {
    expect(tiles.map((tile) => tile.icon)).toEqual([null, null, ICONS.PCM027]);
  });

  it("never takes an inherited property for an icon", () => {
    expect(upgradeTiles([item("constructor", "Odd Part", [])], {})[0]?.icon).toBeNull();
  });
});

describe("signalTiles", () => {
  it("names each flag as a signal and takes its icon", () => {
    const tiles = signalTiles([SIERRA_MIKE, item("PCEF014", "November Foxtrot", [])], ICONS);
    expect(tiles.map((tile) => [tile.key, tile.label, tile.side, tile.icon])).toEqual([
      ["signal-0", "Sierra Mike, signal", "Signal", ICONS.PCEF005],
      ["signal-1", "November Foxtrot, signal", "Signal", null],
    ]);
  });
});

describe("loadout labels", () => {
  it("names an upgrade by its slot and an empty slot by what it lacks", () => {
    expect(upgradeLabel(CONCEALMENT, 5)).toBe("Concealment System Modification 1, slot 5");
    expect(upgradeLabel(null, 2)).toBe("Slot 2, nothing equipped");
    expect(signalLabel(SIERRA_MIKE)).toBe("Sierra Mike, signal");
  });

  it("counts the fitted slots and the flags flown", () => {
    expect(fittedLabel(upgradeTiles(loadout().upgrades, ICONS))).toBe("2 of 3 fitted");
    expect(fittedLabel(upgradeTiles([STEERING, STEERING, STEERING, STEERING, null, CONCEALMENT], ICONS))).toBe("5 of 6 fitted");
    expect(flownLabel(1)).toBe("1 flown");
    expect(flownLabel(4)).toBe("4 flown");
  });
});

describe("loadoutCard", () => {
  const [steering, empty, concealment] = upgradeTiles(loadout().upgrades, ICONS);

  it("shows a fitted upgrade with its slot, its effects one per line and what it changes on this ship", () => {
    expect(concealment && loadoutCard(concealment)).toEqual({
      name: "Concealment System Modification 1",
      side: "Slot 3",
      status: null,
      perks: "-10% Ship detectability range\n-10% Squadron detectability range",
      condition: null,
      heading: "On this ship",
      lines: [{ label: "Surface detection", before: "11.3 km", after: "10.2 km", effect: "better" }],
    });
  });

  it("has no impact section for an item without lines", () => {
    expect(steering && loadoutCard(steering).lines).toEqual([]);
  });

  it("says an empty slot has nothing equipped", () => {
    expect(empty && loadoutCard(empty)).toEqual({
      name: "Empty slot",
      side: "Slot 2",
      status: "Nothing equipped",
      perks: null,
      condition: null,
      heading: "On this ship",
      lines: [],
    });
  });

  it("marks a flag as a signal", () => {
    const [signal] = signalTiles([SIERRA_MIKE], ICONS);
    expect(signal && [loadoutCard(signal).side, loadoutCard(signal).perks]).toEqual(["Signal", "+5% Ship speed"]);
  });
});

describe("skillCard", () => {
  const brisk = { ...slot(13, "Consumable Specialist", 1, 3), description: "+5% Ship speed" };

  it("shows the cost, whether the skill is learned, its perks and what it changes", () => {
    expect(skillCard(brisk, true, BRISK)).toEqual({
      name: "Consumable Specialist",
      side: "1 point",
      status: "Learned",
      perks: "+5% Ship speed",
      condition: "Applies only while the ship is undetected.",
      heading: "On this ship",
      lines: [{ label: "Speed", before: "32.5 kn", after: "33.8 kn", effect: "better" }],
    });
  });

  it("leaves out the condition when no value changes", () => {
    const card = skillCard(brisk, false, { id: 13, lines: [], condition: "undetected" });
    expect([card.status, card.heading, card.condition, card.lines]).toEqual(["Not learned", "If learned", null, []]);
  });
});

describe("cardFor", () => {
  const learned = new Set([13]);

  it("finds the skill of a skill tile with its values once the loadout is read", () => {
    const card = cardFor(skillTileKey(13), CRUISER.skills, learned, LOADED);
    expect([card?.name, card?.status, card?.lines.length]).toEqual(["Consumable Specialist", "Learned", 1]);
  });

  it("shows a skill without values while the loadout is read", () => {
    expect(cardFor(skillTileKey(13), CRUISER.skills, learned, LOADING_LOADOUT)?.lines).toEqual([]);
  });

  it("finds an upgrade slot or a signal by its tile", () => {
    expect(cardFor("upgrade-1", CRUISER.skills, learned, LOADED)?.name).toBe("Empty slot");
    expect(cardFor("signal-0", CRUISER.skills, learned, LOADED)?.name).toBe("Sierra Mike");
  });

  it("has no card for a tile it does not hold", () => {
    expect(cardFor("upgrade-9", CRUISER.skills, learned, LOADED)).toBeNull();
    expect(cardFor("signal-0", CRUISER.skills, learned, LOADING_LOADOUT)).toBeNull();
    expect(cardFor(skillTileKey(999), CRUISER.skills, learned, LOADED)).toBeNull();
  });
});

describe("conditionSentence", () => {
  it("says when a skill applies", () => {
    expect(conditionSentence("undetected")).toBe("Applies only while the ship is undetected.");
    expect(conditionSentence("airDefenseActive")).toBe("Applies only while the ship’s AA defense is active.");
    expect(conditionSentence("other")).toBe("Applies only in certain situations.");
  });

  it("names the level a growing effect is shown at", () => {
    expect(conditionSentence("damaged")).toBe("Shown at half hit points; the effect grows as the ship loses hit points.");
    expect(conditionSentence("stacking")).toBe("Shown at one stack; the effect grows as stacks build up.");
  });
});

describe("formatImpact", () => {
  it("writes distances, times and speeds with their units", () => {
    expect(formatImpact(12.66, "kilometres")).toBe("12.7 km");
    expect(formatImpact(151.4, "metres")).toBe("151 m");
    expect(formatImpact(32.6, "millimetres")).toBe("33 mm");
    expect(formatImpact(9, "seconds")).toBe("9.0 s");
    expect(formatImpact(32.5, "knots")).toBe("32.5 kn");
    expect(formatImpact(7.21, "degreesPerSecond")).toBe("7.2°/s");
  });

  it("keeps one decimal on a percentage below ten", () => {
    expect(formatImpact(13.2, "percent")).toBe("13%");
    expect(formatImpact(7.5, "percent")).toBe("7.5%");
    expect(formatImpact(9.96, "percent")).toBe("10%");
  });

  it("groups hit points and counts with a thin space", () => {
    expect(formatImpact(51300, "hitPoints")).toBe(`51${THIN_SPACE}300`);
    expect(formatImpact(1234.4, "count")).toBe(`1${THIN_SPACE}234`);
  });

  it("groups a plain value from 100 and keeps up to two decimals below", () => {
    expect(formatImpact(1250, "plain")).toBe(`1${THIN_SPACE}250`);
    expect(formatImpact(1.5, "plain")).toBe("1.5");
    expect(formatImpact(0.256, "plain")).toBe("0.26");
    expect(formatImpact(2, "plain")).toBe("2");
  });

  it("shows a value it cannot read as missing", () => {
    expect(formatImpact(Number.NaN, "kilometres")).toBe(MISSING);
  });

  it("never shows a value that rounds to zero as negative", () => {
    expect(formatImpact(-0.04, "percent")).toBe("0.0%");
    expect(formatImpact(-0.04, "kilometres")).toBe("0.0 km");
    expect(formatImpact(-0.04, "seconds")).toBe("0.0 s");
    expect(formatImpact(-0.4, "count")).toBe(formatImpact(0, "count"));
  });
});

describe("visibleLines", () => {
  it("formats each line of an impact", () => {
    expect(visibleLines(BRISK)).toEqual([{ label: "Speed", before: "32.5 kn", after: "33.8 kn", effect: "better" }]);
  });

  it("drops a line whose values read the same once formatted", () => {
    const impact: SkillImpact = {
      id: 3,
      lines: [line("Main battery range", 12.71, 12.74, "kilometres", "better"), line("Reload", 9.4, 8.6, "seconds", "better")],
      condition: null,
    };
    expect(visibleLines(impact).map((row) => row.label)).toEqual(["Reload"]);
  });

  it("has no lines without an impact", () => {
    expect(visibleLines(null)).toEqual([]);
  });
});

describe("card wording", () => {
  it("heads the impact by whether the skill is learned", () => {
    expect(impactHeading(true)).toBe("On this ship");
    expect(impactHeading(false)).toBe("If learned");
    expect(learnedStatus(true)).toBe("Learned");
    expect(learnedStatus(false)).toBe("Not learned");
  });

  it("speaks whether a change is better or worse, and nothing for a neutral one", () => {
    expect(spokenEffect("better")).toBe(", better");
    expect(spokenEffect("worse")).toBe(", worse");
    expect(spokenEffect("neutral")).toBe("");
  });
});

describe("neighbour", () => {
  const rows = skillRows(CRUISER);
  const skill = (id: number) => CRUISER.skills.find((candidate) => candidate.id === id) as SkillSlot;
  const move = (id: number, key: string) => neighbour(rows, skill(id), key)?.id ?? null;

  it("moves along a row and stops at its ends", () => {
    expect(move(3, "ArrowRight")).toBe(13);
    expect(move(13, "ArrowRight")).toBeNull();
    expect(move(13, "ArrowLeft")).toBe(3);
    expect(move(3, "ArrowLeft")).toBeNull();
  });

  it("jumps to the ends of the row with Home and End", () => {
    expect(move(13, "Home")).toBe(3);
    expect(move(3, "End")).toBe(13);
    expect(move(12, "End")).toBe(12);
  });

  it("moves between rows to the nearest column", () => {
    expect(move(13, "ArrowDown")).toBe(8);
    expect(move(27, "ArrowDown")).toBe(17);
    expect(move(12, "ArrowUp")).toBe(17);
    expect(move(12, "ArrowDown")).toBeNull();
    expect(move(3, "ArrowUp")).toBeNull();
  });

  it("passes over an empty row and prefers the lower column on a tie", () => {
    const sparse: SkillGrid = { shipClass: "submarine", skills: [slot(1, "Alpha", 1, 2), slot(2, "Bravo", 3, 1), slot(4, "Charlie", 3, 3)] };
    const alpha = sparse.skills[0] as SkillSlot;
    expect(neighbour(skillRows(sparse), alpha, "ArrowDown")?.id).toBe(2);
  });

  it("ignores other keys", () => {
    expect(move(3, "Enter")).toBeNull();
  });
});

describe("tabStop", () => {
  const rows = skillRows(CRUISER);

  it("keeps the tile last focused", () => {
    expect(tabStop(rows, 17)).toBe(17);
  });

  it("starts on the first tile when none was focused or it left the grid", () => {
    expect(tabStop(rows, null)).toBe(3);
    expect(tabStop(rows, 999)).toBe(3);
    expect(tabStop(skillRows({ shipClass: "submarine", skills: [] }), null)).toBeNull();
  });
});

describe("flatNeighbour", () => {
  const move = (index: number, key: string, count = 8) => flatNeighbour(index, count, 6, key);

  it("moves along a row and stops at its ends", () => {
    expect(move(0, "ArrowRight", 4)).toBe(1);
    expect(move(3, "ArrowRight", 4)).toBeNull();
    expect(move(5, "ArrowRight")).toBeNull();
    expect(move(1, "ArrowLeft")).toBe(0);
    expect(move(0, "ArrowLeft")).toBeNull();
    expect(move(6, "ArrowLeft")).toBeNull();
  });

  it("jumps to the ends of the row with Home and End", () => {
    expect(move(3, "Home")).toBe(0);
    expect(move(0, "End")).toBe(5);
    expect(move(7, "Home")).toBe(6);
    expect(move(6, "End")).toBe(7);
    expect(move(0, "End", 4)).toBe(3);
  });

  it("moves between wrapped rows to the nearest tile below or the same column above", () => {
    expect(move(1, "ArrowDown")).toBe(7);
    expect(move(4, "ArrowDown")).toBe(7);
    expect(move(7, "ArrowUp")).toBe(1);
    expect(move(7, "ArrowDown")).toBeNull();
    expect(move(2, "ArrowUp")).toBeNull();
    expect(move(2, "ArrowDown", 6)).toBeNull();
  });

  it("ignores other keys", () => {
    expect(move(0, "Enter")).toBeNull();
  });
});

describe("flatTabStop", () => {
  it("keeps the tile last focused", () => {
    expect(flatTabStop(6, 3)).toBe(3);
  });

  it("starts on the first tile when none was focused or it left the group", () => {
    expect(flatTabStop(6, null)).toBe(0);
    expect(flatTabStop(2, 4)).toBe(0);
    expect(flatTabStop(0, null)).toBeNull();
  });
});

describe("cardTop", () => {
  const area = { top: 52, bottom: 700 };

  it("places the card below the tile when it fits", () => {
    expect(cardTop({ top: 100, bottom: 140 }, area, 200, 8)).toBe(148);
    expect(cardTop({ top: 444, bottom: 484 }, area, 208, 8)).toBe(492);
  });

  it("flips the card above the tile when there is no room below", () => {
    expect(cardTop({ top: 500, bottom: 540 }, area, 200, 8)).toBe(292);
  });

  it("puts a card that fits neither side below the tile, never over it", () => {
    expect(cardTop({ top: 150, bottom: 190 }, { top: 52, bottom: 300 }, 200, 8)).toBe(198);
  });
});
