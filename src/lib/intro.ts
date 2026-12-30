import type { IconName } from "../components/ui/Icon.svelte";
import type { AppearanceKey } from "./appearance";
import type { ToastRequest } from "./toast.svelte";
import type { Phase, Settings } from "./types";

export type SetupAudience = "welcome" | "release" | "tour";

export type Wash = "teal" | "violet" | "amber" | "green";

export type Hero = { kind: "palettes" } | { kind: "glyphs"; icons: readonly IconName[] };

export type Destination = "notes" | "columns";

export interface FeatureLink {
  label: string;
  opens: Destination;
}

export interface Feature {
  title: string;
  body: string;
  hero: Hero;
  wash: Wash;
  points?: readonly string[];
  link?: FeatureLink;
}

export interface Note {
  title: string;
  body: string;
}

export interface Release {
  version: number;
  appVersion: string;
  highlights: readonly Feature[];
  notes: readonly Note[];
  appearanceSteps: boolean;
}

export interface AppearanceStep {
  title: string;
  keys: readonly AppearanceKey[];
}

export type Page =
  | { kind: "welcome"; feature: Feature }
  | { kind: "highlight"; feature: Feature }
  | { kind: "appearance"; step: AppearanceStep; number: number };

export interface SetupOutcome {
  changed: boolean;
  opens: Destination | null;
}

export const WELCOME_KICKER = "Welcome aboard";

export const WHATS_NEW_KICKER = "What’s new";

export const WHATS_NEW_LIMIT = 3;

export const POINTS_LIMIT = 4;

const CUSTOMIZE_COLUMNS: FeatureLink = { label: "Customize columns", opens: "columns" };

export const WELCOME: readonly Feature[] = [
  {
    title: "The battle table",
    body: "When a battle loads, Crowsnest shows every player’s ship and account statistics for that mode, with each division lettered.",
    hero: { kind: "glyphs", icons: ["users"] },
    wash: "teal",
  },
  {
    title: "This battle",
    body: "Click a teammate and choose This battle to see their captain’s skills, upgrades and signals, then hover one to see what it changes.",
    hero: { kind: "glyphs", icons: ["helm"] },
    wash: "violet",
  },
  {
    title: "Chart room",
    body: "Open the chart button in the title bar to plan on any map with real ship ranges, then present the plan or share it with a code.",
    hero: { kind: "glyphs", icons: ["chart"] },
    wash: "amber",
  },
];

export const WELCOME_COLUMNS: Feature = {
  title: "Your own columns",
  body: "Choose which statistics the battle table shows, and in which order. Change them at any time in Settings, Appearance.",
  hero: { kind: "glyphs", icons: ["columns"] },
  wash: "amber",
  points: [
    "Up to eight at once, for the ship, its type or the whole account",
    "Presets to start from",
    "A plain explanation of each one when you point at it",
  ],
  link: CUSTOMIZE_COLUMNS,
};

export const RELEASES: readonly Release[] = [
  {
    version: 1,
    appVersion: "1.1.0",
    appearanceSteps: true,
    highlights: [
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
    notes: [
      {
        title: "Colour palettes",
        body: "Show tiers in Muted, Vibrant or Colour-blind friendly colours.",
      },
      {
        title: "Live previews",
        body: "In Settings, point at an appearance option to see the player table in it before you choose.",
      },
      {
        title: "Keep on top",
        body: "The pin in the title bar keeps Crowsnest above the game, without a trip to Settings.",
      },
    ],
  },
  {
    version: 2,
    appVersion: "1.2.0",
    appearanceSteps: false,
    highlights: [
      {
        title: "Stats by mode",
        body: "Ranked, Clan, Co-op and Operations battles now show each player’s statistics in that mode, or Random battle statistics when the mode has none.",
        hero: { kind: "glyphs", icons: ["layers"] },
        wash: "green",
      },
    ],
    notes: [
      {
        title: "Stats by mode",
        body: "Ranked, Clan, Co-op and Operations battles now show each player’s statistics in that mode, or Random battle statistics when the mode has none.",
      },
    ],
  },
  {
    version: 7,
    appVersion: "1.3.0",
    appearanceSteps: false,
    highlights: [
      {
        title: "Captain builds",
        body: "Click a player on your team and choose This battle to see their captain’s skills, upgrades and signals.",
        hero: { kind: "glyphs", icons: ["helm"] },
        wash: "violet",
        points: [
          "Hover a skill to see what it does and how it changes the ship",
          "Hover an upgrade or signal to see what it changes",
        ],
      },
      {
        title: "Account rating",
        body: "The Account columns and each team’s figures now show personal rating across every ship a player has sailed.",
        hero: { kind: "glyphs", icons: ["user"] },
        wash: "teal",
      },
      {
        title: "Division letters",
        body: "Every division in a battle now has a letter of its own, so allies and enemies never share one.",
        hero: { kind: "glyphs", icons: ["users"] },
        wash: "amber",
      },
    ],
    notes: [
      {
        title: "Account rating",
        body: "The Account columns and each team’s figures now show personal rating across every ship a player has sailed.",
      },
      {
        title: "Division letters",
        body: "Every division in a battle now has a letter of its own, so allies and enemies never share one.",
      },
      {
        title: "Captain builds",
        body: "Click a player on your team and choose This battle to see their captain’s skills.",
      },
      {
        title: "Skill cards",
        body: "Hover a captain skill under This battle to see what it does and how it changes that ship’s values.",
      },
      {
        title: "Upgrades and signals",
        body: "Hover a teammate’s upgrades and signals under This battle to see what each one changes on their ship.",
      },
    ],
  },
  {
    version: 8,
    appVersion: "1.4.0",
    appearanceSteps: false,
    highlights: [
      {
        title: "Chart room",
        body: "Open the chart button in the title bar to plan on any map, with its cap layouts ready to draw over.",
        hero: { kind: "glyphs", icons: ["chart"] },
        wash: "amber",
        points: [
          "Place friendly and enemy ships with their real detection, gun, torpedo and radar rings",
          "Give each phase of a battle its own page",
          "Talk a plan through with ink and a laser pointer",
          "Share a plan with a code",
        ],
      },
    ],
    notes: [
      {
        title: "Chart room",
        body: "Open the chart button in the title bar to plan on any map, with its cap layouts ready to draw over.",
      },
      {
        title: "Real ship ranges",
        body: "Place friendly and enemy ships, pick the exact ship, and show its detection, gun, torpedo and radar rings.",
      },
      {
        title: "Present and share",
        body: "Give each phase of a battle its own page, talk it through with ink and a laser pointer, and share a plan with a code.",
      },
    ],
  },
  {
    version: 9,
    appVersion: "1.5.0",
    appearanceSteps: false,
    highlights: [
      {
        title: "Chart room tools",
        body: "Plan faster with new tools on the board.",
        hero: { kind: "glyphs", icons: ["turn"] },
        wash: "violet",
        points: [
          "Turn several ships together",
          "Mirror a selection onto the other half of the map",
          "Resize ship icons, one at a time or all at once",
          "Group plans in the plan list",
        ],
      },
    ],
    notes: [
      {
        title: "Ship icon size",
        body: "Select ships in the Chart room and drag Icon size, or use that size for every ship in the plan and each one you add next.",
      },
      {
        title: "Turn together",
        body: "Select several ships and drag the turn handle on the board, or pick a turn from the right-click menu, to turn them as one.",
      },
      {
        title: "Mirrored copies",
        body: "Mirror a selection onto the other half of the map, from the inspector or the right-click menu, to plan the other side with the same moves.",
      },
      {
        title: "Plan groups",
        body: "Drag a plan into or out of a group in the plan list, and right-click a plan or group for its options.",
      },
      {
        title: "Ruler from the menu",
        body: "Choose Ruler in the right-click menu on the board, then click where it starts and where it ends.",
      },
      {
        title: "New ship defaults",
        body: "New ships face right at a slightly larger size, and destroyers start with their detection ring off.",
      },
    ],
  },
  {
    version: 10,
    appVersion: "1.6.0",
    appearanceSteps: false,
    highlights: [],
    notes: [
      {
        title: "Lighter while waiting",
        body: "Crowsnest now shows its status in the title bar as a still dot, so it uses almost no processor time while it waits beside the game.",
      },
    ],
  },
  {
    version: 11,
    appVersion: "1.7.0",
    appearanceSteps: false,
    highlights: [],
    notes: [
      {
        title: "New icon",
        body: "Find Crowsnest in the taskbar and Start menu by its new icon, a galleon’s fighting top drawn like an old sea chart.",
      },
      {
        title: "Steadier statistics",
        body: "When Wargaming stumbles, missing rows in the battle table fill in on their own, and This battle still shows captain builds after you are sunk.",
      },
    ],
  },
  {
    version: 12,
    appVersion: "1.7.2",
    appearanceSteps: false,
    highlights: [],
    notes: [
      {
        title: "Patient with Wargaming",
        body: "When Wargaming answers slowly, Crowsnest now waits up to fifteen seconds for each answer instead of giving up early.",
      },
    ],
  },
  {
    version: 13,
    appVersion: "1.8.0",
    appearanceSteps: false,
    highlights: [
      {
        title: "Release notes",
        body: "See what every Crowsnest update changed in Settings, under About.",
        hero: { kind: "glyphs", icons: ["notes"] },
        wash: "green",
      },
    ],
    notes: [
      {
        title: "Release notes",
        body: "Settings, About lists what each Crowsnest update changed, newest first.",
      },
      {
        title: "Shorter What’s new",
        body: "After an update, What’s new shows at most three cards, and new players get a short welcome instead.",
      },
    ],
  },
  {
    version: 14,
    appVersion: "1.9.0",
    appearanceSteps: false,
    highlights: [
      {
        title: "Chart room refinements",
        body: "Plan, tidy and share faster across the Chart room.",
        hero: { kind: "glyphs", icons: ["mirror"] },
        wash: "teal",
        points: [
          "Export several plans at once",
          "Flip a selection to the other half of the map",
          "An Ink ring in the right-click menu",
          "Page options on a right-click",
        ],
      },
    ],
    notes: [
      {
        title: "Export several plans",
        body: "Ctrl+click or Shift+click plans in the plan list, then right-click them to copy every plan’s code in one go.",
      },
      {
        title: "Open several codes",
        body: "Paste several plan codes into Open a plan, and Crowsnest opens every one of them.",
      },
      {
        title: "Flip in place",
        body: "Flip vertically and Flip horizontally now move the selected ships to the other half of the map instead of adding a copy, so duplicate first to keep the originals.",
      },
      {
        title: "Page options",
        body: "Right-click a page tab at the bottom of the Chart room for its options, in place of the three-dots button.",
      },
      {
        title: "Centred page tabs",
        body: "Page names and clocks now sit in the middle of their tabs.",
      },
      {
        title: "Select off map",
        body: "Drag a selection box past the edge of the map to pick up ships that were moved off it.",
      },
      {
        title: "Ink ring",
        body: "The Discuss ring in the board’s right-click menu is now Ink, led by the ink pen and eraser, and the presenting menu gains the eraser.",
      },
    ],
  },
  {
    version: 15,
    appVersion: "1.10.0",
    appearanceSteps: false,
    highlights: [
      {
        title: "Export pictures",
        body: "Pick several plans, right-click and export a picture of every page, as a ZIP or as one picture on the clipboard.",
        hero: { kind: "glyphs", icons: ["download"] },
        wash: "amber",
      },
    ],
    notes: [
      {
        title: "Export pictures",
        body: "Export several plans from the plan list to save a ZIP with a PNG of every page, or copy every page as one picture for a clan chat.",
      },
      {
        title: "Clearer picks",
        body: "Picked plans in the plan list now stand out in a solid fill, so they no longer look like the row under the pointer.",
      },
      {
        title: "Open a code",
        body: "Open a code at the bottom of the plan list is where codes are pasted now, so sharing a plan shows only its picture and its code.",
      },
    ],
  },
  {
    version: 16,
    appVersion: "1.11.0",
    appearanceSteps: false,
    highlights: [
      {
        title: "Ship log",
        body: "Open the ship button in the title bar for a full page about the ship you are playing.",
        hero: { kind: "glyphs", icons: ["ship"] },
        wash: "teal",
        points: [
          "Your averages, records and weapon accuracy in that ship",
          "Your numbers against your whole account",
          "Each battle added a few minutes after it ends",
        ],
      },
      {
        title: "Clan details",
        body: "Click any clan tag to see the clan, its average statistics and every member.",
        hero: { kind: "glyphs", icons: ["users"] },
        wash: "violet",
      },
      {
        title: "Your own columns",
        body: "Choose which statistics the battle table shows, and sort both teams by any of them.",
        hero: { kind: "glyphs", icons: ["columns"] },
        wash: "amber",
        points: [
          "Up to eight at once, in the order you like",
          "More to choose from, such as karma, accuracy and records",
          "Click a column heading to sort, and again to flip the order",
        ],
        link: CUSTOMIZE_COLUMNS,
      },
    ],
    notes: [
      {
        title: "Ship log",
        body: "The ship button in the title bar opens a page about the ship you are playing, with your averages, records, weapon accuracy and latest battles, updated a few minutes after each battle ends.",
      },
      {
        title: "Clan details",
        body: "Click a clan tag in the battle table to see the clan’s description, average statistics and members, with a personal rating for each member who shares their statistics.",
      },
      {
        title: "Choose your columns",
        body: "Customize columns in Settings, Appearance sets which statistics the battle table shows, up to eight, in any order and with presets to start from.",
      },
      {
        title: "More statistics",
        body: "Columns can now show karma, spotting damage, potential damage, accuracy, records and more, for the ship, for every ship of that type or for the whole account.",
      },
      {
        title: "Community karma",
        body: "The Community karma column shows votes from wows-karma.com, a fan website that Crowsnest contacts only while you show that column.",
      },
      {
        title: "Sort the table",
        body: "Click a column heading in the battle table to sort both teams by it, and again to flip the order. The sort stays for every battle until you press Reset sort in the title bar.",
      },
      {
        title: "Page shortcuts",
        body: "Press Ctrl+1 to Ctrl+4 for the battle table, the Ship log, the Chart room and Settings.",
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

function newestFirst(releases: readonly Release[]): Release[] {
  return [...releases].sort((left, right) => right.version - left.version);
}

function appearancePages(): Page[] {
  return APPEARANCE_STEPS.map((step, index): Page => ({ kind: "appearance", step, number: index + 1 }));
}

function welcomePages(): Page[] {
  return WELCOME.map((feature): Page => ({ kind: "welcome", feature }));
}

function whatsNewPages(unseen: readonly Release[]): Page[] {
  return newestFirst(unseen)
    .flatMap((release) => release.highlights)
    .slice(0, WHATS_NEW_LIMIT)
    .map((feature): Page => ({ kind: "highlight", feature }));
}

export function onboardingPages(
  audience: SetupAudience,
  introSeen: Settings["introSeen"],
  releases: readonly Release[] = RELEASES,
): Page[] {
  if (audience === "tour") {
    return appearancePages();
  }
  if (audience === "welcome") {
    return [...welcomePages(), ...appearancePages(), { kind: "welcome", feature: WELCOME_COLUMNS }];
  }
  const unseen = releases.filter((release) => release.version > (introSeen ?? 0));
  const highlights = whatsNewPages(unseen);
  return unseen.some((release) => release.appearanceSteps) ? [...highlights, ...appearancePages()] : highlights;
}

export function introAudience(
  settings: Pick<Settings, "introSeen" | "welcomePending">,
  releases: readonly Release[] = RELEASES,
): SetupAudience | null {
  if (settings.welcomePending) {
    return "welcome";
  }
  return onboardingPages("release", settings.introSeen, releases).length > 0 ? "release" : null;
}

export function introCanOpen(phase: Phase, onMonitor: boolean): boolean {
  return onMonitor && phase === "waiting";
}

export function introInterrupted(audience: SetupAudience | null, phase: Phase | undefined): boolean {
  const givesWayToBattle = audience === "welcome" || audience === "release";
  return givesWayToBattle && phase !== undefined && phase !== "waiting";
}

export function closingChange(audience: SetupAudience): Partial<Settings> | null {
  switch (audience) {
    case "welcome":
      return { introSeen: INTRO_VERSION, welcomePending: false };
    case "release":
      return { introSeen: INTRO_VERSION };
    case "tour":
      return null;
  }
}

export function pageKicker(page: Page): string {
  switch (page.kind) {
    case "welcome":
      return WELCOME_KICKER;
    case "highlight":
      return WHATS_NEW_KICKER;
    case "appearance":
      return `Appearance, step ${page.number} of ${APPEARANCE_STEPS.length}`;
  }
}

export function notesLinkOn(pages: readonly Page[], index: number): boolean {
  const noLaterHighlight = !pages.slice(index + 1).some((page) => page.kind === "highlight");
  return pages[index]?.kind === "highlight" && noLaterHighlight;
}

export function releaseNotes(releases: readonly Release[] = RELEASES): { appVersion: string; notes: readonly Note[] }[] {
  return newestFirst(releases)
    .filter((release) => release.notes.length > 0)
    .map(({ appVersion, notes }) => ({ appVersion, notes }));
}

export function setupToast(audience: SetupAudience, outcome: SetupOutcome): ToastRequest | null {
  if (!outcome.changed) {
    return null;
  }
  return audience === "tour"
    ? { title: "Appearance saved", body: "The player table now uses your new look." }
    : { title: "Appearance saved", body: "Change it any time in Settings, Appearance." };
}
