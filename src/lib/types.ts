export type Region = "eu" | "na" | "asia";
export type InstallSource = "gameCenter" | "steam" | "defaultPath" | "manual";
export type Relation = "me" | "ally" | "enemy";
export type ShipClass = "destroyer" | "cruiser" | "battleship" | "airCarrier" | "submarine" | "unknown";

export interface GameInstall {
  root: string;
  source: InstallSource;
  build: number | null;
  clientVersion: string | null;
  replaysDir: string;
  replaysEnabled: boolean;
  region: Region | null;
}

export interface Ship {
  id: number;
  name: string;
  tier: number;
  class: ShipClass;
  nation: string;
  isPremium: boolean;
  isSpecial: boolean;
}

export interface ArenaVehicle {
  playerId: number;
  name: string;
  relation: Relation;
  shipId: number;
}

export interface ArenaInfo {
  startedAt: string;
  mapId: number | null;
  mapName: string;
  mapDisplayName: string;
  matchGroup: string;
  gameType: string;
  scenario: string;
  playersPerTeam: number;
  playerName: string;
  playerVehicle: string;
  clientVersion: string;
  vehicles: ArenaVehicle[];
}

export type StatMode = "random" | "ranked" | "coop" | "operations" | "clan";

export interface StatSource {
  mode: StatMode;
  fallback: boolean;
}

export interface StatLine {
  battles: number;
  wins: number;
  winRate: number | null;
  avgDamage: number | null;
  avgFrags: number | null;
  avgXp: number | null;
  survivalRate: number | null;
  personalRating: number | null;
  detail: StatDetail | null;
}

export interface StatDetail {
  killRatio: number | null;
  avgPlanes: number | null;
  avgSpotting: number | null;
  avgPotential: number | null;
  avgShipsSpotted: number | null;
  avgCapture: number | null;
  avgDefence: number | null;
  mainAccuracy: number | null;
  torpedoAccuracy: number | null;
  secondaryAccuracy: number | null;
  maxDamage: number | null;
  maxFrags: number | null;
  maxXp: number | null;
  maxPlanes: number | null;
}

export type ShipStatsState = "pending" | "ready" | "unavailable";

export type PlayerStats =
  | { kind: "pending" }
  | { kind: "bot" }
  | { kind: "hidden"; accountId: number }
  | { kind: "notFound" }
  | { kind: "failed"; reason: string }
  | {
      kind: "loaded";
      accountId: number;
      overall: StatLine;
      overallSolo: StatLine | null;
      overallDiv2: StatLine | null;
      overallDiv3: StatLine | null;
      ship: StatLine | null;
      shipSolo: StatLine | null;
      shipDiv2: StatLine | null;
      shipDiv3: StatLine | null;
      sameClass: StatLine | null;
      sameClassSolo: StatLine | null;
      shipState: ShipStatsState;
      createdAt: number | null;
      karma: number | null;
      communityKarma: number | null;
    };

export interface ExpectedStats {
  damage: number;
  frags: number;
  winRate: number;
}

export interface Player {
  name: string;
  relation: Relation;
  clanTag: string | null;
  clanId: number | null;
  ship: Ship | null;
  shipId: number;
  expected: ExpectedStats | null;
  division: number | null;
  stats: PlayerStats;
}

export interface Team {
  players: Player[];
}

export type KarmaState = "off" | "pending" | "ready" | "unavailable";

export interface KarmaStates {
  karma: KarmaState;
  communityKarma: KarmaState;
}

export interface Battle extends KarmaStates {
  id: string;
  region: Region | null;
  arena: ArenaInfo;
  statSource: StatSource;
  allies: Team;
  enemies: Team;
}

export interface SkillSlot {
  id: number;
  name: string;
  description: string | null;
  cost: number;
  column: number;
  icon: string | null;
}

export interface SkillGrid {
  shipClass: ShipClass;
  skills: SkillSlot[];
}

export interface SkillCatalog {
  build: number;
  grids: SkillGrid[];
}

export type CaptainBuild = { kind: "learned"; skills: number[] } | { kind: "unknown" };

export interface CaptainReport {
  battleId: string;
  build: number;
  players: Record<string, CaptainBuild>;
}

export type ImpactUnit =
  | "kilometres"
  | "metres"
  | "millimetres"
  | "seconds"
  | "knots"
  | "degreesPerSecond"
  | "percent"
  | "hitPoints"
  | "count"
  | "plain";

export type ImpactEffect = "better" | "worse" | "neutral";

export interface ImpactLine {
  label: string;
  before: number;
  after: number;
  unit: ImpactUnit;
  effect: ImpactEffect;
}

export type SkillCondition =
  | "undetected"
  | "detected"
  | "enemyNearby"
  | "noEnemyNearby"
  | "outnumbered"
  | "airDefenseActive"
  | "consumableActive"
  | "lowBattery"
  | "damaged"
  | "stacking"
  | "other";

export interface SkillImpact {
  id: number;
  lines: ImpactLine[];
  condition: SkillCondition | null;
}

export interface LoadoutItem {
  key: string;
  name: string;
  effects: string[];
  lines: ImpactLine[];
}

export interface ShipLoadout {
  skills: SkillImpact[];
  upgrades: (LoadoutItem | null)[];
  signals: LoadoutItem[];
}

export interface CaptainImpacts {
  battleId: string;
  players: Record<string, ShipLoadout>;
  icons: Record<string, string>;
}

export type Split = "all" | "solo" | "div2" | "div3";

export interface WeaponRecord {
  shots: number | null;
  hits: number | null;
  frags: number;
  bestFrags: number;
}

export type WeaponKind = "main" | "secondary" | "torpedoes" | "aircraft" | "ramming";

export interface ShipRecord {
  wins: number;
  losses: number;
  draws: number;
  survived: number;
  survivedWins: number;
  distance: number | null;
  maxDamage: number | null;
  maxFrags: number | null;
  maxXp: number | null;
  maxPlanes: number | null;
  maxSpotting: number | null;
  maxPotential: number | null;
  maxShipsSpotted: number | null;
  weapons: Record<WeaponKind, WeaponRecord>;
}

export interface AccountBest {
  value: number;
  ship: string | null;
}

export type AccountBestKind = "maxDamage" | "maxFrags" | "maxXp" | "maxPlanes" | "maxSpotting" | "maxPotential" | "maxShipsSpotted";

export interface LogEntry {
  id: string;
  at: string;
  map: string | null;
  battles: number;
  wins: number;
  draws: number;
  survived: number;
  damage: number | null;
  frags: number | null;
  planes: number | null;
  xp: number;
  personalRating: number | null;
  ratingAfter: number | null;
  thisSession: boolean;
}

export interface ShipSheet {
  mode: StatMode;
  lines: Record<Split, StatLine | null>;
  account: StatLine | null;
  record: ShipRecord;
  accountBests: Record<AccountBestKind, AccountBest | null>;
  sessionStart: StatLine | null;
  session: StatLine | null;
  entries: LogEntry[];
}

export type ShipLogState =
  | { kind: "none" }
  | { kind: "loading" }
  | { kind: "ready" }
  | { kind: "hidden" }
  | { kind: "unavailable"; reason: string };

export type LogCount =
  | { kind: "playing" }
  | { kind: "counting" }
  | { kind: "late"; checkedAt: string }
  | { kind: "current"; at: string };

export interface ShipLog {
  state: ShipLogState;
  count: LogCount;
  playerName: string | null;
  ship: Ship | null;
  mode: StatMode;
  expected: ExpectedStats | null;
  sheets: ShipSheet[];
}

export type ClanRole =
  | "commander"
  | "executiveOfficer"
  | "recruitmentOfficer"
  | "commissionedOfficer"
  | "officer"
  | "private";

export type RatingState = "pending" | "ready" | "unavailable";

export interface ClanMember {
  accountId: number;
  name: string;
  role: ClanRole;
  joinedAt: number;
  lastBattleAt: number | null;
  overall: StatLine | null;
  hidden: boolean;
  ratingState: RatingState;
}

export interface ClanReport {
  id: number;
  region: Region;
  tag: string;
  name: string;
  description: string;
  leaderName: string;
  createdAt: number;
  members: ClanMember[];
}

export interface ClanRatings {
  clanId: number;
  ratings: Record<string, number | null>;
}

export type Phase =
  | "needsInstall"
  | "needsApplicationId"
  | "replaysDisabled"
  | "waiting"
  | "loading"
  | "inBattle";

export type NoticeLevel = "info" | "warning" | "error";

export interface Notice {
  level: NoticeLevel;
  message: string;
}

export interface Snapshot {
  phase: Phase;
  connected: boolean;
  install: GameInstall | null;
  battle: Battle | null;
  notice: Notice | null;
}

export type Theme = "system" | "dark" | "light";
export type Density = "comfortable" | "compact";
export type TextSize = "small" | "normal" | "large";
export type Palette = "muted" | "vibrant" | "friendly";
export type Highlight = "none" | "edge" | "fill";
export type HighlightStat = "personalRating" | "shipWinRate" | "accountWinRate" | "averageDamage";
export type TeamAverage = "mean" | "weighted" | "median";

export interface ColumnSort {
  column: string;
  descending: boolean;
}

export interface Settings {
  installPath: string | null;
  replaysDirOverride: string | null;
  regionOverride: Region | null;
  applicationId: string | null;
  theme: Theme;
  density: Density;
  textSize: TextSize;
  palette: Palette;
  coloredValues: boolean;
  highlight: Highlight;
  highlightStat: HighlightStat;
  teamAverage: TeamAverage;
  soloStats: boolean;
  showClanTags: boolean;
  columns: string[];
  ownColumns: string[];
  sort: ColumnSort | null;
  alwaysOnTop: boolean;
  closeToTray: boolean;
  checkForUpdates: boolean;
  introSeen: number | null;
  welcomePending: boolean;
}

export interface AppInfo {
  version: string;
  hasBundledApplicationId: boolean;
}
