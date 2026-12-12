import type { IconName } from "../components/ui/Icon.svelte";
import type { AppearanceKey } from "./appearance";
import type { ToastRequest } from "./toast.svelte";
import type { Phase, Settings } from "./types";

export type SetupAudience = "release" | "tour";

export type Wash = "teal" | "violet" | "amber" | "green";

export type Hero = { kind: "palettes" } | { kind: "glyphs"; icons: readonly IconName[] };

export interface Feature {
  title: string;
  body: string;
  hero: Hero;
  wash: Wash;
}

export interface Release {
  version: number;
  features: readonly Feature[];
  appearanceSteps: boolean;
}

export interface AppearanceStep {
  title: string;
  keys: readonly AppearanceKey[];
}

export type Page = { kind: "feature"; feature: Feature } | { kind: "appearance"; step: AppearanceStep; number: number };

export interface SetupOutcome {
  changed: boolean;
}

export const RELEASES: readonly Release[] = [
  {
    version: 1,
    appearanceSteps: true,
    features: [
      {
        title: "Colour palettes",
        body: "Show tiers in Muted, Vibrant or Colour-blind friendly colours.",
        hero: { kind: "palettes" },
        wash: "violet",
      },
      {
        title: "Live previews",
        body: "In Settings, point at an appearance option to see the player table in it before you choose.",
        hero: { kind: "glyphs", icons: ["eye"] },
        wash: "teal",
      },
      {
        title: "Keep on top",
        body: "The pin in the title bar keeps Crowsnest above the game, without a trip to Settings.",
        hero: { kind: "glyphs", icons: ["pin"] },
        wash: "amber",
      },
    ],
  },
  {
    version: 2,
    appearanceSteps: false,
    features: [
      {
        title: "Stats by mode",
        body: "Ranked, Clan, Co-op and Operations battles now show each player’s statistics in that mode, or Random battle statistics when the mode has none.",
        hero: { kind: "glyphs", icons: ["layers"] },
        wash: "green",
      },
    ],
  },
  {
    version: 3,
    appearanceSteps: false,
    features: [
      {
        title: "Account rating",
        body: "The Account columns and each team’s figures now show personal rating across every ship a player has sailed.",
        hero: { kind: "glyphs", icons: ["user"] },
        wash: "teal",
      },
    ],
  },
  {
    version: 4,
    appearanceSteps: false,
    features: [
      {
        title: "Division letters",
        body: "Every division in a battle now has a letter of its own, so allies and enemies never share one.",
        hero: { kind: "glyphs", icons: ["users"] },
        wash: "amber",
      },
    ],
  },
  {
    version: 5,
    appearanceSteps: false,
    features: [
      {
        title: "Captain builds",
        body: "Click a player on your team and choose This battle to see their captain’s skills.",
        hero: { kind: "glyphs", icons: ["helm"] },
        wash: "violet",
      },
    ],
  },
  {
    version: 6,
    appearanceSteps: false,
    features: [
      {
        title: "Skill cards",
        body: "Hover a captain skill under This battle to see what it does and how it changes that ship’s values.",
        hero: { kind: "glyphs", icons: ["cursor"] },
        wash: "teal",
      },
    ],
  },
  {
    version: 7,
    appearanceSteps: false,
    features: [
      {
        title: "Upgrades and signals",
        body: "Hover a teammate’s upgrades and signals under This battle to see what each one changes on their ship.",
        hero: { kind: "glyphs", icons: ["flag"] },
        wash: "violet",
      },
    ],
  },
  {
    version: 8,
    appearanceSteps: false,
    features: [
      {
        title: "Chart room",
        body: "Open the chart button in the title bar to plan on any map, with its cap layouts ready to draw over.",
        hero: { kind: "glyphs", icons: ["chart"] },
        wash: "teal",
      },
      {
        title: "Real ship ranges",
        body: "Place friendly and enemy ships, pick the exact ship, and show its detection, gun, torpedo and radar rings.",
        hero: { kind: "glyphs", icons: ["rings"] },
        wash: "amber",
      },
      {
        title: "Present and share",
        body: "Give each phase of a battle its own page, talk it through with ink and a laser pointer, and share a plan with a code.",
        hero: { kind: "glyphs", icons: ["share"] },
        wash: "violet",
      },
    ],
  },
  {
    version: 9,
    appearanceSteps: false,
    features: [
      {
        title: "Ship icon size",
        body: "Select ships in the Chart room and drag Icon size, or use that size for every ship in the plan and each one you add next.",
        hero: { kind: "glyphs", icons: ["resize"] },
        wash: "teal",
      },
      {
        title: "Turn together",
        body: "Select several ships and drag the turn handle on the board, or pick a turn from the right-click menu, to turn them as one.",
        hero: { kind: "glyphs", icons: ["turn"] },
        wash: "amber",
      },
      {
        title: "Mirrored copies",
        body: "Mirror a selection onto the other half of the map, from the inspector or the right-click menu, to plan the other side with the same moves.",
        hero: { kind: "glyphs", icons: ["mirror"] },
        wash: "violet",
      },
      {
        title: "Plan groups",
        body: "Drag a plan into or out of a group in the plan list, and right-click a plan or group for its options.",
        hero: { kind: "glyphs", icons: ["folder"] },
        wash: "green",
      },
      {
        title: "Ruler from the menu",
        body: "Choose Ruler in the right-click menu on the board, then click where it starts and where it ends.",
        hero: { kind: "glyphs", icons: ["ruler"] },
        wash: "teal",
      },
      {
        title: "New ship defaults",
        body: "New ships face right at a slightly larger size, and destroyers start with their detection ring off.",
        hero: { kind: "glyphs", icons: ["anchor"] },
        wash: "amber",
      },
    ],
  },
  {
    version: 10,
    appearanceSteps: false,
    features: [
      {
        title: "Lighter while waiting",
        body: "Crowsnest now shows its status in the title bar as a still dot, so it uses almost no processor time while it waits beside the game.",
        hero: { kind: "glyphs", icons: ["gauge"] },
        wash: "green",
      },
    ],
  },
  {
    version: 11,
    appearanceSteps: false,
    features: [
      {
        title: "New icon",
        body: "Find Crowsnest in the taskbar and Start menu by its new icon, a galleon’s fighting top drawn like an old sea chart.",
        hero: { kind: "glyphs", icons: ["anchor"] },
        wash: "amber",
      },
      {
        title: "Steadier statistics",
        body: "When Wargaming stumbles, missing rows in the battle table fill in on their own, and This battle still shows captain builds after you are sunk.",
        hero: { kind: "glyphs", icons: ["refresh"] },
        wash: "teal",
      },
    ],
  },
];

export const INTRO_VERSION = RELEASES[RELEASES.length - 1]?.version ?? 0;

export const APPEARANCE_STEPS: readonly AppearanceStep[] = [
  { title: "Theme and size", keys: ["theme", "textSize", "density"] },
  { title: "Colour", keys: ["palette", "coloredValues"] },
  { title: "Rows", keys: ["highlight", "highlightStat", "showClanTags"] },
];

export function onboardingPages(
  audience: SetupAudience,
  introSeen: Settings["introSeen"],
  releases: readonly Release[] = RELEASES,
): Page[] {
  const appearance: Page[] = APPEARANCE_STEPS.map((step, index) => ({ kind: "appearance", step, number: index + 1 }));
  if (audience === "tour") {
    return appearance;
  }
  const unseen = releases.filter((release) => release.version > (introSeen ?? 0));
  const features: Page[] = unseen.flatMap((release) =>
    release.features.map((feature): Page => ({ kind: "feature", feature })),
  );
  return unseen.some((release) => release.appearanceSteps) ? [...features, ...appearance] : features;
}

export function introAudience(
  introSeen: Settings["introSeen"],
  releases: readonly Release[] = RELEASES,
): SetupAudience | null {
  return onboardingPages("release", introSeen, releases).length > 0 ? "release" : null;
}

export function introCanOpen(phase: Phase, onMonitor: boolean): boolean {
  return onMonitor && phase === "waiting";
}

export function introInterrupted(audience: SetupAudience | null, phase: Phase | undefined): boolean {
  return audience === "release" && phase !== undefined && phase !== "waiting";
}

export function setupToast(audience: SetupAudience, outcome: SetupOutcome): ToastRequest | null {
  if (!outcome.changed) {
    return null;
  }
  return audience === "tour"
    ? { title: "Appearance saved", body: "The player table now uses your new look." }
    : { title: "Appearance saved", body: "Change it any time in Settings, Appearance." };
}
