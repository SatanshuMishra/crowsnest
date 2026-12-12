import { describe, expect, it } from "vitest";
import {
  INTRO_VERSION,
  RELEASES,
  introAudience,
  introCanOpen,
  introInterrupted,
  onboardingPages,
  setupToast,
  type Page,
  type Release,
} from "./intro";

const NEXT_RELEASE: Release = {
  version: INTRO_VERSION + 1,
  appearanceSteps: false,
  features: [
    {
      title: "Division marks",
      body: "Players who queued together share a mark.",
      hero: { kind: "glyphs", icons: ["user"] },
      wash: "green",
    },
  ],
};

const LATER = [...(RELEASES as Release[]), NEXT_RELEASE];

const EVERY_RELEASE = [
  "Colour palettes",
  "Live previews",
  "Keep on top",
  "Stats by mode",
  "Account rating",
  "Division letters",
  "Captain builds",
  "Skill cards",
  "Upgrades and signals",
  "Chart room",
  "Real ship ranges",
  "Present and share",
  "Ship icon size",
  "Turn together",
  "Mirrored copies",
  "Plan groups",
  "Ruler from the menu",
  "New ship defaults",
  "Lighter while waiting",
  "New icon",
  "Steadier statistics",
  "step 1",
  "step 2",
  "step 3",
];

function titles(pages: Page[]): string[] {
  return pages.map((page) => (page.kind === "feature" ? page.feature.title : `step ${page.number}`));
}

describe("onboardingPages", () => {
  it("shows every player what is new and then the appearance steps, whether they installed or updated", () => {
    expect(titles(onboardingPages("release", null))).toEqual(EVERY_RELEASE);
    expect(titles(onboardingPages("release", 0))).toEqual(EVERY_RELEASE);
  });

  it("shows someone who saw the first release the later pages without the appearance steps", () => {
    const later = titles(onboardingPages("release", 1));
    expect(later).toContain("Stats by mode");
    expect(later).not.toContain("Colour palettes");
    expect(later).not.toContain("step 1");
  });

  it("shows someone who saw release 2 the account rating page alone", () => {
    expect(titles(onboardingPages("release", 2, RELEASES.slice(0, 3)))).toEqual(["Account rating"]);
  });

  it("shows someone who saw release 3 the division letters page alone", () => {
    expect(titles(onboardingPages("release", 3, RELEASES.slice(0, 4)))).toEqual(["Division letters"]);
  });

  it("shows someone who saw release 4 the captain builds page alone", () => {
    expect(titles(onboardingPages("release", 4, RELEASES.slice(0, 5)))).toEqual(["Captain builds"]);
  });

  it("shows someone who saw release 5 the skill cards page alone", () => {
    expect(titles(onboardingPages("release", 5, RELEASES.slice(0, 6)))).toEqual(["Skill cards"]);
  });

  it("shows someone who saw release 6 the upgrades and signals page alone", () => {
    expect(titles(onboardingPages("release", 6, RELEASES.slice(0, 7)))).toEqual(["Upgrades and signals"]);
  });

  it("shows someone who saw release 7 the three Chart room pages alone", () => {
    expect(titles(onboardingPages("release", 7, RELEASES.slice(0, 8)))).toEqual([
      "Chart room",
      "Real ship ranges",
      "Present and share",
    ]);
  });

  it("gives every Chart room page a glyph hero from the title bar icon set and its own wash", () => {
    const release = RELEASES.find((entry) => entry.version === 8);
    expect(release?.appearanceSteps).toBe(false);
    expect(release?.features.map((feature) => feature.hero)).toEqual([
      { kind: "glyphs", icons: ["chart"] },
      { kind: "glyphs", icons: ["rings"] },
      { kind: "glyphs", icons: ["share"] },
    ]);
    expect(new Set(release?.features.map((feature) => feature.wash)).size).toBe(3);
  });

  it("shows someone who saw release 8 the six Chart room tuning pages alone", () => {
    expect(titles(onboardingPages("release", 8, RELEASES.slice(0, 9)))).toEqual([
      "Ship icon size",
      "Turn together",
      "Mirrored copies",
      "Plan groups",
      "Ruler from the menu",
      "New ship defaults",
    ]);
  });

  it("gives every tuning page its own glyph and never repeats a wash on neighbouring pages", () => {
    const release = RELEASES.find((entry) => entry.version === 9);
    expect(release?.appearanceSteps).toBe(false);
    expect(release?.features.map((feature) => feature.hero)).toEqual([
      { kind: "glyphs", icons: ["resize"] },
      { kind: "glyphs", icons: ["turn"] },
      { kind: "glyphs", icons: ["mirror"] },
      { kind: "glyphs", icons: ["folder"] },
      { kind: "glyphs", icons: ["ruler"] },
      { kind: "glyphs", icons: ["anchor"] },
    ]);
    const washes = release?.features.map((feature) => feature.wash) ?? [];
    expect(washes.every((wash, index) => index === 0 || wash !== washes[index - 1])).toBe(true);
  });

  it("shows someone who saw release 9 the still status dot page alone", () => {
    expect(titles(onboardingPages("release", 9, RELEASES.slice(0, 10)))).toEqual(["Lighter while waiting"]);
  });

  it("gives the status dot page a glyph hero on a wash unlike the page before it", () => {
    const release = RELEASES.find((entry) => entry.version === 10);
    const before = RELEASES.find((entry) => entry.version === 9)?.features.at(-1);
    expect(release?.appearanceSteps).toBe(false);
    expect(release?.features[0]?.hero.kind).toBe("glyphs");
    expect(release?.features[0]?.wash).not.toBe(before?.wash);
  });

  it("shows someone who saw release 10 the new icon and steadier statistics pages", () => {
    expect(titles(onboardingPages("release", 10))).toEqual(["New icon", "Steadier statistics"]);
  });

  it("gives the new icon page a glyph hero, never the app icon, on a wash unlike the page before it", () => {
    const release = RELEASES.find((entry) => entry.version === 11);
    const before = RELEASES.find((entry) => entry.version === 10)?.features.at(-1);
    expect(release?.appearanceSteps).toBe(false);
    expect(release?.features[0]?.hero).toEqual({ kind: "glyphs", icons: ["anchor"] });
    expect(release?.features[0]?.wash).not.toBe(before?.wash);
  });

  it("gives the steadier statistics page a refresh glyph on a wash unlike the new icon page", () => {
    const features = RELEASES.find((entry) => entry.version === 11)?.features ?? [];
    expect(features.map((feature) => feature.title)).toEqual(["New icon", "Steadier statistics"]);
    expect(features[1]?.hero).toEqual({ kind: "glyphs", icons: ["refresh"] });
    expect(features[1]?.wash).not.toBe(features[0]?.wash);
  });

  it("gives a tour from Settings the appearance steps alone", () => {
    expect(titles(onboardingPages("tour", INTRO_VERSION))).toEqual(["step 1", "step 2", "step 3"]);
  });

  it("shows only the features of a later release to someone who already saw this one", () => {
    expect(titles(onboardingPages("release", INTRO_VERSION, LATER))).toEqual(["Division marks"]);
  });

  it("keeps the appearance steps for someone who never saw this release", () => {
    expect(titles(onboardingPages("release", null, LATER))).toEqual([
      "Colour palettes",
      "Live previews",
      "Keep on top",
      "Stats by mode",
      "Account rating",
      "Division letters",
      "Captain builds",
      "Skill cards",
      "Upgrades and signals",
      "Chart room",
      "Real ship ranges",
      "Present and share",
      "Ship icon size",
      "Turn together",
      "Mirrored copies",
      "Plan groups",
      "Ruler from the menu",
      "New ship defaults",
      "Lighter while waiting",
      "New icon",
      "Steadier statistics",
      "Division marks",
      "step 1",
      "step 2",
      "step 3",
    ]);
  });
});

describe("introAudience", () => {
  it("opens the release onboarding for anyone who has not seen the latest release", () => {
    expect(introAudience(null)).toBe("release");
    expect(introAudience(0)).toBe("release");
    expect(introAudience(1, LATER)).toBe("release");
  });

  it("stays closed once the latest release has been seen", () => {
    expect(introAudience(INTRO_VERSION)).toBeNull();
    expect(introAudience(INTRO_VERSION + 1)).toBeNull();
    expect(introAudience(NEXT_RELEASE.version, LATER)).toBeNull();
  });

  it("stays closed for a release with nothing to show", () => {
    const quiet = [...LATER, { version: NEXT_RELEASE.version + 1, appearanceSteps: false, features: [] }];
    expect(introAudience(NEXT_RELEASE.version, quiet)).toBeNull();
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
  it("gives way to a battle that starts while the release onboarding is open", () => {
    expect(introInterrupted("release", "loading")).toBe(true);
    expect(introInterrupted("release", "inBattle")).toBe(true);
  });

  it("leaves a tour from Settings and a quiet monitor alone", () => {
    expect(introInterrupted("tour", "loading")).toBe(false);
    expect(introInterrupted("release", "waiting")).toBe(false);
    expect(introInterrupted(null, "loading")).toBe(false);
    expect(introInterrupted("release", undefined)).toBe(false);
  });
});

describe("setupToast", () => {
  it("confirms a changed look", () => {
    expect(setupToast("release", { changed: true })).toEqual({
      title: "Appearance saved",
      body: "Change it any time in Settings, Appearance.",
    });
    expect(setupToast("tour", { changed: true })?.body).toBe("The player table now uses your new look.");
  });

  it("stays quiet when nothing changed", () => {
    expect(setupToast("release", { changed: false })).toBeNull();
    expect(setupToast("tour", { changed: false })).toBeNull();
  });
});
