import { describe, expect, it } from "vitest";
import {
  MAX_POINTS,
  buildFor,
  cacheByKey,
  captainView,
  gridColumns,
  gridFor,
  keepPolling,
  learnedSkills,
  pointsSpent,
  skillInitials,
  skillLabel,
  skillRows,
  spentLabel,
} from "./captain";
import type { CaptainReport, SkillCatalog, SkillGrid, SkillSlot } from "./types";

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
    expect(buildFor(report({ Kestrel_7: { kind: "notSpotted" } }), "battle-2", "Kestrel_7")).toBeNull();
  });

  it("treats a player the report does not name as unmatched", () => {
    expect(buildFor(report({}), "battle-1", "Kestrel_7")).toEqual({ kind: "unknown" });
    expect(buildFor(report({}), "battle-1", "constructor")).toEqual({ kind: "unknown" });
  });
});

describe("keepPolling", () => {
  it("polls until the build is learned", () => {
    expect(keepPolling(null)).toBe(true);
    expect(keepPolling({ kind: "notSpotted" })).toBe(true);
    expect(keepPolling({ kind: "unknown" })).toBe(true);
    expect(keepPolling({ kind: "learned", skills: [] })).toBe(false);
  });
});

describe("captainView", () => {
  it("passes on a build with no skills to show", () => {
    expect(captainView({ kind: "notSpotted" }, "cruiser", null)).toEqual({ kind: "notSpotted" });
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
