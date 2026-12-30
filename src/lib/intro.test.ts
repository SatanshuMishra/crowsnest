import { describe, expect, it } from "vitest";
import {
  APPEARANCE_STEPS,
  INTRO_VERSION,
  POINTS_LIMIT,
  RELEASES,
  WELCOME,
  WELCOME_COLUMNS,
  WELCOME_KICKER,
  WHATS_NEW_KICKER,
  WHATS_NEW_LIMIT,
  closingChange,
  introAudience,
  introCanOpen,
  introInterrupted,
  notesLinkOn,
  onboardingPages,
  pageKicker,
  releaseNotes,
  setupToast,
  type Feature,
  type Page,
  type Release,
  type SetupAudience,
  type Wash,
} from "./intro";

const FIRST_STEP_WASH: Wash = "teal";

const LAST_STEP_WASH: Wash = "green";

const STEPS = ["step 1", "step 2", "step 3"];

const NEWEST_CARDS = ["Ship log", "Clan details", "Your own columns"];

function card(title: string, wash: Wash): Feature {
  return { title, body: `${title} on the battle table.`, hero: { kind: "glyphs", icons: ["user"] }, wash };
}

function laterRelease(highlights: readonly Feature[]): Release {
  return {
    version: INTRO_VERSION + 1,
    appVersion: "1.12.0",
    appearanceSteps: false,
    highlights,
    notes: [{ title: "Division marks", body: "Players who queued together share a mark." }],
  };
}

const FOUR_CARDS = laterRelease([
  card("Division marks", "green"),
  card("Ship notes", "teal"),
  card("Map filters", "amber"),
  card("Team colours", "violet"),
]);

const TWO_CARDS = laterRelease([card("Division marks", "green"), card("Ship notes", "teal")]);

const NOTES_ONLY = laterRelease([]);

function titles(pages: readonly Page[]): string[] {
  return pages.map((page) => (page.kind === "appearance" ? `step ${page.number}` : page.feature.title));
}

function semanticParts(appVersion: string): number[] {
  return appVersion.split(".").map(Number);
}

function semanticallyAfter(later: string, earlier: string): boolean {
  const laterParts = semanticParts(later);
  const earlierParts = semanticParts(earlier);
  const differing = laterParts.findIndex((part, index) => part !== earlierParts[index]);
  return differing >= 0 && (laterParts[differing] ?? 0) > (earlierParts[differing] ?? 0);
}

function neighboursDiffer(washes: readonly Wash[]): boolean {
  return washes.every((wash, index) => index === 0 || wash !== washes[index - 1]);
}

const EVERY_CARD: readonly Feature[] = [...WELCOME, WELCOME_COLUMNS, ...RELEASES.flatMap((release) => release.highlights)];

describe("onboardingPages", () => {
  it("welcomes a new player with three pages about Crowsnest, the appearance steps and then their columns", () => {
    const pages = onboardingPages("welcome", null);
    expect(titles(pages)).toEqual(["The battle table", "This battle", "Chart room", ...STEPS, "Your own columns"]);
    expect(pages.slice(0, WELCOME.length).every((page) => page.kind === "welcome")).toBe(true);
    expect(titles(onboardingPages("welcome", INTRO_VERSION))).toEqual(titles(pages));
  });

  it("describes Crowsnest as it is, never as something now or new", () => {
    expect([...WELCOME, WELCOME_COLUMNS].filter((feature) => /\b(now|new)\b/i.test(feature.body))).toEqual([]);
  });

  it("shows a player who updated from 1.10.0 or anything older the three 1.11.0 cards, ending with the columns", () => {
    expect(titles(onboardingPages("release", 15))).toEqual(NEWEST_CARDS);
    expect(titles(onboardingPages("release", 12))).toEqual(NEWEST_CARDS);
    expect(titles(onboardingPages("release", 1))).toEqual(NEWEST_CARDS);
  });

  it("adds the appearance steps for a player who saw no release", () => {
    expect(titles(onboardingPages("release", null))).toEqual([...NEWEST_CARDS, ...STEPS]);
    expect(titles(onboardingPages("release", 0))).toEqual([...NEWEST_CARDS, ...STEPS]);
  });

  it("links to Customize columns from the columns page of the Welcome and of What’s new alone", () => {
    const linked = (pages: readonly Page[]) =>
      pages.flatMap((page) => (page.kind !== "appearance" && page.feature.link ? [[page.feature.title, page.feature.link.opens]] : []));
    expect(linked(onboardingPages("welcome", null))).toEqual([["Your own columns", "columns"]]);
    expect(linked(onboardingPages("release", 15))).toEqual([["Your own columns", "columns"]]);
  });

  it("shows every What’s new page as a card from a release", () => {
    expect(onboardingPages("release", 1).every((page) => page.kind === "highlight")).toBe(true);
  });

  it("shows only the first three cards of a later release with four", () => {
    const later = [...RELEASES, FOUR_CARDS];
    expect(titles(onboardingPages("release", INTRO_VERSION, later))).toEqual([
      "Division marks",
      "Ship notes",
      "Map filters",
    ]);
    expect(titles(onboardingPages("release", 11, later))).toEqual(["Division marks", "Ship notes", "Map filters"]);
  });

  it("puts the newest release’s cards before older ones", () => {
    expect(titles(onboardingPages("release", 11, [...RELEASES, TWO_CARDS]))).toEqual([
      "Division marks",
      "Ship notes",
      "Ship log",
    ]);
  });

  it("gives a tour from Settings the appearance steps alone", () => {
    expect(titles(onboardingPages("tour", INTRO_VERSION))).toEqual(STEPS);
    expect(titles(onboardingPages("tour", null))).toEqual(STEPS);
  });
});

describe("WELCOME and RELEASES", () => {
  it("keeps the release numbers players already saved and ends at release 16", () => {
    expect(RELEASES.map((release) => [release.version, release.appVersion])).toEqual([
      [1, "1.1.0"],
      [2, "1.2.0"],
      [7, "1.3.0"],
      [8, "1.4.0"],
      [9, "1.5.0"],
      [10, "1.6.0"],
      [11, "1.7.0"],
      [12, "1.7.2"],
      [13, "1.8.0"],
      [14, "1.9.0"],
      [15, "1.10.0"],
      [16, "1.11.0"],
    ]);
    expect(INTRO_VERSION).toBe(16);
    expect(INTRO_VERSION).toBe(RELEASES.at(-1)?.version);
  });

  it("numbers releases in strictly increasing order", () => {
    const versions = RELEASES.map((release) => release.version);
    expect(versions.every((version, index) => index === 0 || version > (versions[index - 1] ?? version))).toBe(true);
  });

  it("orders app versions as semantic versions", () => {
    const appVersions = RELEASES.map((release) => release.appVersion);
    expect(appVersions.every((appVersion) => /^\d+\.\d+\.\d+$/.test(appVersion))).toBe(true);
    expect(
      appVersions.every((appVersion, index) => index === 0 || semanticallyAfter(appVersion, appVersions[index - 1] ?? "")),
    ).toBe(true);
  });

  it("records at least one note for every release", () => {
    expect(RELEASES.filter((release) => release.notes.length === 0)).toEqual([]);
  });

  it("never gives a release more cards than What’s new shows", () => {
    expect(RELEASES.filter((release) => release.highlights.length > WHATS_NEW_LIMIT)).toEqual([]);
  });

  it("never lists more than four points under a card", () => {
    expect(POINTS_LIMIT).toBe(4);
    expect(EVERY_CARD.filter((feature) => (feature.points?.length ?? 0) > POINTS_LIMIT)).toEqual([]);
  });

  it("names every card in two or three words", () => {
    const wordCounts = EVERY_CARD.map((feature) => feature.title.split(" ").length);
    expect(wordCounts.every((count) => count === 2 || count === 3)).toBe(true);
  });

  it("never repeats a wash on neighbouring pages", () => {
    expect(neighboursDiffer(WELCOME.map((feature) => feature.wash))).toBe(true);
    expect(RELEASES.every((release) => neighboursDiffer(release.highlights.map((feature) => feature.wash)))).toBe(
      true,
    );
    expect(WELCOME.at(-1)?.wash).not.toBe(FIRST_STEP_WASH);
    expect(WELCOME_COLUMNS.wash).not.toBe(LAST_STEP_WASH);
  });

  it("points the release that ships the release notes at them with the notes glyph", () => {
    const notesRelease = RELEASES.find((release) => release.appVersion === "1.8.0");
    expect(notesRelease?.highlights.map((feature) => feature.hero)).toEqual([{ kind: "glyphs", icons: ["notes"] }]);
  });

  it("groups the 1.9.0 Chart room changes on one card under the flip glyph, with every change in the notes", () => {
    const chartRelease = RELEASES.find((release) => release.appVersion === "1.9.0");
    expect(chartRelease?.highlights.map((feature) => [feature.title, feature.hero])).toEqual([
      ["Chart room refinements", { kind: "glyphs", icons: ["mirror"] }],
    ]);
    expect(chartRelease?.highlights[0]?.points).toHaveLength(4);
    expect(chartRelease?.notes).toHaveLength(7);
  });

  it("gives 1.10.0 one picture export card and a note for each change", () => {
    const exportRelease = RELEASES.find((release) => release.appVersion === "1.10.0");
    expect(exportRelease?.highlights.map((feature) => [feature.title, feature.hero])).toEqual([
      ["Export pictures", { kind: "glyphs", icons: ["download"] }],
    ]);
    expect(exportRelease?.notes.map((note) => note.title)).toEqual(["Export pictures", "Clearer picks", "Open a code"]);
  });

  it("gives 1.11.0 a card for each new area and a note for each change", () => {
    const newest = RELEASES.at(-1);
    expect(newest?.appVersion).toBe("1.11.0");
    expect(newest?.appearanceSteps).toBe(false);
    expect(newest?.highlights.map((feature) => feature.title)).toEqual(NEWEST_CARDS);
    expect(newest?.notes.map((note) => note.title)).toEqual([
      "Ship log",
      "Clan details",
      "Choose your columns",
      "More statistics",
      "Community karma",
      "Sort the table",
      "Page shortcuts",
    ]);
  });
});

describe("introAudience", () => {
  it("welcomes a new player whatever release they have recorded", () => {
    expect(introAudience({ introSeen: null, welcomePending: true })).toBe("welcome");
    expect(introAudience({ introSeen: 11, welcomePending: true })).toBe("welcome");
    expect(introAudience({ introSeen: INTRO_VERSION, welcomePending: true })).toBe("welcome");
  });

  it("shows What’s new to a player who updated", () => {
    expect(introAudience({ introSeen: 11, welcomePending: false })).toBe("release");
    expect(introAudience({ introSeen: null, welcomePending: false })).toBe("release");
  });

  it("stays closed once the latest release has been seen", () => {
    expect(introAudience({ introSeen: INTRO_VERSION, welcomePending: false })).toBeNull();
    expect(introAudience({ introSeen: INTRO_VERSION + 1, welcomePending: false })).toBeNull();
  });

  it("stays closed for a later release with notes but no cards", () => {
    expect(introAudience({ introSeen: INTRO_VERSION, welcomePending: false }, [...RELEASES, NOTES_ONLY])).toBeNull();
  });
});

describe("closingChange", () => {
  it("records the Welcome as seen along with every release so far", () => {
    expect(closingChange("welcome")).toEqual({ introSeen: INTRO_VERSION, welcomePending: false });
  });

  it("records every release so far after What’s new", () => {
    expect(closingChange("release")).toEqual({ introSeen: INTRO_VERSION });
  });

  it("records nothing after a tour from Settings", () => {
    expect(closingChange("tour")).toBeNull();
  });
});

describe("pageKicker", () => {
  it("heads a Welcome page Welcome aboard", () => {
    const [first] = onboardingPages("welcome", null);
    expect(first && pageKicker(first)).toBe("Welcome aboard");
    expect(WELCOME_KICKER).toBe("Welcome aboard");
  });

  it("heads a What’s new page without naming a version", () => {
    const [first] = onboardingPages("release", 11);
    expect(first && pageKicker(first)).toBe("What’s new");
    expect(WHATS_NEW_KICKER).toBe("What’s new");
  });

  it("numbers each appearance step out of three", () => {
    expect(onboardingPages("tour", null).map(pageKicker)).toEqual([
      "Appearance, step 1 of 3",
      "Appearance, step 2 of 3",
      "Appearance, step 3 of 3",
    ]);
    expect(APPEARANCE_STEPS).toHaveLength(3);
  });
});

describe("notesLinkOn", () => {
  function linkedPages(pages: readonly Page[]): boolean[] {
    return pages.map((_, index) => notesLinkOn(pages, index));
  }

  it("links to the release notes from the last What’s new card alone", () => {
    expect(linkedPages(onboardingPages("release", 15))).toEqual([false, false, true]);
    expect(linkedPages(onboardingPages("release", INTRO_VERSION, [...RELEASES, TWO_CARDS]))).toEqual([false, true]);
  });

  it("keeps the link on the last card when the appearance steps follow", () => {
    expect(linkedPages(onboardingPages("release", null))).toEqual([false, false, true, false, false, false]);
  });

  it("shows no link in the Welcome or a tour", () => {
    expect(linkedPages(onboardingPages("welcome", null)).some(Boolean)).toBe(false);
    expect(linkedPages(onboardingPages("tour", null)).some(Boolean)).toBe(false);
  });

  it("shows no link past the last page", () => {
    const pages = onboardingPages("release", 11);
    expect(notesLinkOn(pages, pages.length)).toBe(false);
    expect(notesLinkOn([], 0)).toBe(false);
  });
});

describe("releaseNotes", () => {
  it("lists every release newest first, starting with 1.11.0", () => {
    expect(releaseNotes().map((release) => release.appVersion)).toEqual([
      "1.11.0",
      "1.10.0",
      "1.9.0",
      "1.8.0",
      "1.7.2",
      "1.7.0",
      "1.6.0",
      "1.5.0",
      "1.4.0",
      "1.3.0",
      "1.2.0",
      "1.1.0",
    ]);
    expect(releaseNotes()[2]?.notes.map((note) => note.title)).toEqual([
      "Export several plans",
      "Open several codes",
      "Flip in place",
      "Page options",
      "Centred page tabs",
      "Select off map",
      "Ink ring",
    ]);
    expect(releaseNotes()[3]?.notes.map((note) => note.title)).toEqual(["Release notes", "Shorter What’s new"]);
  });

  it("keeps changes that never had a card", () => {
    const upkeep = releaseNotes().find((release) => release.appVersion === "1.7.2");
    expect(upkeep?.notes.map((note) => note.title)).toEqual(["Patient with Wargaming"]);
  });

  it("leaves out a release with nothing to note", () => {
    const silent: Release = { ...NOTES_ONLY, notes: [] };
    expect(releaseNotes([...RELEASES, silent])[0]?.appVersion).toBe("1.11.0");
  });
});

describe("introCanOpen", () => {
  it("opens only on the monitor while waiting for a battle", () => {
    expect(introCanOpen("waiting", true)).toBe(true);
    expect(introCanOpen("inBattle", true)).toBe(false);
    expect(introCanOpen("loading", true)).toBe(false);
    expect(introCanOpen("needsInstall", true)).toBe(false);
    expect(introCanOpen("waiting", false)).toBe(false);
  });
});

describe("introInterrupted", () => {
  it("gives way to a battle that starts while the Welcome or What’s new is open", () => {
    const interruptible: readonly SetupAudience[] = ["welcome", "release"];
    expect(interruptible.every((audience) => introInterrupted(audience, "loading"))).toBe(true);
    expect(interruptible.every((audience) => introInterrupted(audience, "inBattle"))).toBe(true);
  });

  it("leaves a tour from Settings, a closed card and a quiet monitor alone", () => {
    expect(introInterrupted("tour", "loading")).toBe(false);
    expect(introInterrupted("tour", "inBattle")).toBe(false);
    expect(introInterrupted(null, "loading")).toBe(false);
    expect(introInterrupted("welcome", "waiting")).toBe(false);
    expect(introInterrupted("release", "waiting")).toBe(false);
    expect(introInterrupted("welcome", undefined)).toBe(false);
    expect(introInterrupted("release", undefined)).toBe(false);
  });
});

describe("setupToast", () => {
  it("confirms a changed look", () => {
    const pointsToSettings = { title: "Appearance saved", body: "Change it any time in Settings, Appearance." };
    expect(setupToast("release", { changed: true, opens: null })).toEqual(pointsToSettings);
    expect(setupToast("welcome", { changed: true, opens: null })).toEqual(pointsToSettings);
    expect(setupToast("release", { changed: true, opens: "notes" })).toEqual(pointsToSettings);
    expect(setupToast("tour", { changed: true, opens: null })?.body).toBe(
      "The player table now uses your new look.",
    );
  });

  it("stays quiet when nothing changed", () => {
    expect(setupToast("welcome", { changed: false, opens: null })).toBeNull();
    expect(setupToast("release", { changed: false, opens: "notes" })).toBeNull();
    expect(setupToast("tour", { changed: false, opens: null })).toBeNull();
  });
});
