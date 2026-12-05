import { chartApi } from "./api";
import { DEFAULT_KNOTS } from "./geometry";
import type {
  CatalogState,
  ChartCap,
  ChartCatalog,
  ChartLayout,
  ChartMap,
  ChartShip,
  Point,
  RangeKindId,
  ShipBuild,
  ShipClass,
  ShipElement,
  Side,
  Team,
} from "./types";

export const CONCEALED_BUILD = 0.9 * 0.9 * 0.97;

export interface ClassDefaults {
  conceal: number;
  air: number;
  speed: number;
  main?: number;
  torp?: number[];
  ping?: number;
}

export const CLASS_DEFAULTS: Readonly<Record<ShipClass, ClassDefaults>> = {
  dd: { conceal: 7.4, air: 3.4, speed: 36, main: 11.5, torp: [10.5] },
  ca: { conceal: 14.5, air: 9.0, speed: 33, main: 17.0 },
  bb: { conceal: 17.0, air: 10.5, speed: 30, main: 22.0 },
  cv: { conceal: 14.0, air: 12.0, speed: 32 },
  ss: { conceal: 6.0, air: 2.2, speed: 32, torp: [10.5], ping: 10.5 },
};

export type RangeStatKey =
  | "conceal"
  | "air"
  | "main"
  | "torp"
  | "radar"
  | "hydro"
  | "subLoc"
  | "hydrophone"
  | "ping"
  | "airstrike";

export interface RangeKind {
  id: RangeKindId;
  label: string;
  key: RangeStatKey;
  build: boolean;
  dash: string;
  fill: number;
  width?: number;
  describe: string;
}

export const RANGE_KINDS: readonly RangeKind[] = [
  { id: "detect", label: "Detection", key: "conceal", build: true, dash: "", fill: 0.05, describe: "Surface detection" },
  { id: "air", label: "Air detection", key: "air", build: true, dash: "1 5", fill: 0, describe: "Seen by aircraft" },
  { id: "main", label: "Main battery", key: "main", build: false, dash: "", fill: 0, width: 0.8, describe: "Gun range" },
  { id: "torp", label: "Torpedoes", key: "torp", build: false, dash: "10 4 2 4", fill: 0, describe: "Torpedo range" },
  { id: "radar", label: "Radar", key: "radar", build: false, dash: "7 5", fill: 0.08, describe: "Surveillance Radar" },
  { id: "hydro", label: "Hydro", key: "hydro", build: false, dash: "2 4", fill: 0.05, describe: "Hydroacoustic Search" },
  {
    id: "subLoc",
    label: "Sub surveillance",
    key: "subLoc",
    build: false,
    dash: "3 3",
    fill: 0,
    describe: "Submarine Surveillance",
  },
  { id: "hydrophone", label: "Hydrophone", key: "hydrophone", build: false, dash: "1 3", fill: 0, describe: "Hydrophone" },
  { id: "ping", label: "Sonar ping", key: "ping", build: false, dash: "6 2", fill: 0, describe: "Sonar ping range" },
  {
    id: "airstrike",
    label: "Airstrike",
    key: "airstrike",
    build: false,
    dash: "12 3 3 3",
    fill: 0,
    describe: "Airstrike reach",
  },
];

export const RANGE_BY_ID: ReadonlyMap<RangeKindId, RangeKind> = new Map(RANGE_KINDS.map((kind) => [kind.id, kind]));

export type ModeFamily = "random" | "ranked" | "clan" | "tournament" | "free";

export interface GameMode {
  id: string;
  label: string;
  family: ModeFamily;
}

export interface ChartMode extends GameMode {
  caps: ChartCap[];
  unseen: boolean;
}

export const FREE_MODE: ChartMode = { id: "free", label: "Map only", family: "free", caps: [], unseen: false };

export const GAME_MODES: readonly GameMode[] = [
  { id: "domination_3point", label: "Domination", family: "random" },
  { id: "domination_4point", label: "Domination, four caps", family: "random" },
  { id: "domination_4point_romb", label: "Domination, diamond", family: "random" },
  { id: "domination_localweather_3point", label: "Domination, storm", family: "random" },
  { id: "domination_2point", label: "Standard battle", family: "random" },
  { id: "armsrace", label: "Arms Race", family: "random" },
  { id: "cvc_domination", label: "Clan battle", family: "clan" },
];

export const OCCASIONAL_MODES: readonly GameMode[] = [
  { id: "domination_4point_alt", label: "Domination, four caps, alternate", family: "random" },
  { id: "domination_special", label: "Domination, special", family: "random" },
  { id: "ranked_domination", label: "Ranked battle", family: "ranked" },
  { id: "cvc_domination_brawl", label: "Clan brawl", family: "clan" },
  { id: "domination_tournament_3point", label: "Tournament", family: "tournament" },
  { id: "domination_tournament_4point", label: "Tournament, four caps", family: "tournament" },
  { id: "domination_tournament_4point_alt", label: "Tournament, four caps, alternate", family: "tournament" },
];

const NAMED_MODE_IDS: ReadonlySet<string> = new Set(
  [...GAME_MODES, ...OCCASIONAL_MODES, FREE_MODE].map((mode) => mode.id),
);

export function modeLabel(id: string): string {
  const words = id.replaceAll("_", " ").trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

const ROMAN = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI"];

export const roman = (tier: number): string => (tier === 11 ? "★" : (ROMAN[tier] ?? String(tier)));

const NATIONS: Readonly<Record<string, string>> = {
  USA: "U.S.A.",
  Russia: "U.S.S.R.",
  United_Kingdom: "U.K.",
  Pan_America: "Pan-America",
  Pan_Asia: "Pan-Asia",
};

export const nationName = (nation: string): string => NATIONS[nation] ?? nation.replaceAll("_", " ");

export function foldName(text: string): string {
  return Array.from(text.normalize("NFD"))
    .filter((character) => {
      const code = character.codePointAt(0) ?? 0;
      return code < 0x300 || code > 0x36f;
    })
    .join("")
    .toLowerCase();
}

export interface CatalogIndex {
  build: number | null;
  maps: ChartMap[];
  ships: ChartShip[];
  layouts: ChartLayout[];
  mapsById: ReadonlyMap<string, ChartMap>;
  shipsById: ReadonlyMap<string, ChartShip>;
  foldedNames: readonly string[];
  modesByMap: ReadonlyMap<string, ChartMode[]>;
}

export type CatalogSource = Pick<ChartCatalog, "build" | "maps" | "layouts" | "ships">;

function modesFrom(layouts: readonly ChartLayout[]): ChartMode[] {
  const seen = new Map(layouts.map((layout) => [layout.modeId, layout.caps]));
  const everyday = GAME_MODES.map((mode): ChartMode => {
    const caps = seen.get(mode.id);
    return caps ? { ...mode, caps, unseen: false } : { ...mode, caps: [], unseen: true };
  });
  const occasional = OCCASIONAL_MODES.flatMap((mode): ChartMode[] => {
    const caps = seen.get(mode.id);
    return caps ? [{ ...mode, caps, unseen: false }] : [];
  });
  const unnamed = [...seen]
    .filter(([id]) => !NAMED_MODE_IDS.has(id))
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([id, caps]): ChartMode => ({ id, label: modeLabel(id), family: "random", caps, unseen: false }));
  return [...everyday, ...occasional, ...unnamed, FREE_MODE];
}

const UNSEEN_MODES = modesFrom([]);

function modesByMap(layouts: readonly ChartLayout[]): Map<string, ChartMode[]> {
  const mapIds = [...new Set(layouts.map((layout) => layout.mapId))];
  return new Map(
    mapIds.map((mapId) => [mapId, modesFrom(layouts.filter((layout) => layout.mapId === mapId))]),
  );
}

export function indexCatalog(source: CatalogSource): CatalogIndex {
  const maps = source.maps.filter((map) => map.km > 0).sort((a, b) => a.name.localeCompare(b.name));
  return {
    build: source.build,
    maps,
    ships: source.ships,
    layouts: source.layouts,
    mapsById: new Map(maps.map((map) => [map.id, map])),
    shipsById: new Map(source.ships.map((ship) => [ship.id, ship])),
    foldedNames: source.ships.map((ship) => foldName(ship.name)),
    modesByMap: modesByMap(source.layouts),
  };
}

export const EMPTY_INDEX: CatalogIndex = indexCatalog({ build: null, maps: [], layouts: [], ships: [] });

export function withLayouts(index: CatalogIndex, layouts: ChartLayout[]): CatalogIndex {
  return { ...index, layouts, modesByMap: modesByMap(layouts) };
}

export function mapById(index: CatalogIndex, id: string | null | undefined): ChartMap | null {
  return (id ? index.mapsById.get(id) : undefined) ?? index.maps[0] ?? null;
}

export function modesOf(index: CatalogIndex, map: Pick<ChartMap, "id"> | null): ChartMode[] {
  return (map ? index.modesByMap.get(map.id) : undefined) ?? UNSEEN_MODES;
}

export function modeOf(
  index: CatalogIndex,
  map: Pick<ChartMap, "id"> | null,
  modeId: string | null | undefined,
): ChartMode {
  const list = modesOf(index, map);
  return list.find((mode) => mode.id === modeId) ?? list.find((mode) => !mode.unseen) ?? FREE_MODE;
}

export function seenModeCount(index: CatalogIndex, map: Pick<ChartMap, "id">): number {
  return modesOf(index, map).filter((mode) => !mode.unseen && mode.family !== "free").length;
}

export function shipById(index: CatalogIndex, id: string | null | undefined): ChartShip | null {
  return id ? (index.shipsById.get(id) ?? null) : null;
}

export interface ShipSearch {
  cls?: ShipClass | null;
  minTier?: number;
  limit?: number;
}

export function searchShips(index: CatalogIndex, query: string, options: ShipSearch = {}): ChartShip[] {
  const { cls = null, minTier = 8, limit = 40 } = options;
  const needle = foldName(query.trim());
  const hits = index.ships.flatMap((ship, position) => {
    if (cls && ship.cls !== cls) return [];
    if (!needle && ship.tier < minTier) return [];
    const at = needle ? (index.foldedNames[position] ?? "").indexOf(needle) : 0;
    if (at < 0) return [];
    return [{ ship, score: (at === 0 ? 0 : 1) + (11 - ship.tier) * 0.1 }];
  });
  return hits
    .sort((a, b) => a.score - b.score || a.ship.name.localeCompare(b.ship.name))
    .slice(0, limit)
    .map((hit) => hit.ship);
}

export interface ShipStats {
  name: string | null;
  cls: ShipClass;
  conceal: number;
  air: number;
  speed: number | null;
  main: number | null;
  torp: number[];
  radar: number | null;
  hydro: number | null;
  hydroTorp: number | null;
  airstrike: number | null;
  subLoc: number | null;
  hydrophone: number | null;
  ping: number | null;
}

export type ShipLike = Pick<ShipElement, "shipId" | "cls">;
export type BuiltShipLike = Pick<ShipElement, "shipId" | "cls" | "build" | "torpIndex">;

export function classStats(cls: ShipClass): ShipStats {
  const defaults = CLASS_DEFAULTS[cls];
  return {
    name: null,
    cls,
    conceal: defaults.conceal,
    air: defaults.air,
    speed: defaults.speed,
    main: defaults.main ?? null,
    torp: defaults.torp ?? [],
    radar: null,
    hydro: null,
    hydroTorp: null,
    airstrike: null,
    subLoc: null,
    hydrophone: null,
    ping: defaults.ping ?? null,
  };
}

export function statsFor(index: CatalogIndex, element: ShipLike): ShipStats {
  return shipById(index, element.shipId) ?? classStats(element.cls);
}

export function torpedoChoice(torpedoes: readonly number[], torpIndex: number | undefined): number {
  const last = torpedoes.length - 1;
  return Math.max(0, Math.min(last, Math.round(torpIndex ?? last)));
}

function statValue(stats: ShipStats, key: RangeStatKey, torpIndex: number | undefined): number | null {
  return key === "torp" ? (stats.torp[torpedoChoice(stats.torp, torpIndex)] ?? null) : stats[key];
}

export function rangeOf(stats: ShipStats, kindId: RangeKindId, build: ShipBuild, torpIndex?: number): number | null {
  const kind = RANGE_BY_ID.get(kindId);
  const value = kind ? statValue(stats, kind.key, torpIndex) : null;
  if (!kind || value === null || value === 0) return null;
  const built = kind.build && build !== "stock" ? value * CONCEALED_BUILD : value;
  return Math.round(built * 100) / 100;
}

export function rangeValue(index: CatalogIndex, element: BuiltShipLike, kindId: RangeKindId): number | null {
  return rangeOf(statsFor(index, element), kindId, element.build, element.torpIndex);
}

export function availableRanges(index: CatalogIndex, element: ShipLike): RangeKind[] {
  const stats = statsFor(index, element);
  return RANGE_KINDS.filter((kind) => rangeOf(stats, kind.id, "stock") !== null);
}

export function speedOf(index: CatalogIndex, element: ShipLike): number {
  return statsFor(index, element).speed ?? DEFAULT_KNOTS;
}

export type CompassSide =
  | "north"
  | "north-east"
  | "east"
  | "south-east"
  | "south"
  | "south-west"
  | "west"
  | "north-west";

const COMPASS: readonly CompassSide[] = [
  "north",
  "north-east",
  "east",
  "south-east",
  "south",
  "south-west",
  "west",
  "north-west",
];

const TEAMS: readonly Team[] = [0, 1];

export const otherTeam = (team: Team): Team => (team === 0 ? 1 : 0);

function centroid(points: readonly Point[]): Point {
  const sum = points.reduce<Point>((total, point) => [total[0] + point[0], total[1] + point[1]], [0, 0]);
  return [sum[0] / points.length, sum[1] / points.length];
}

export type TeamAnchors = Partial<Record<Team, Point>>;

export function teamAnchors(mode: Pick<ChartMode, "caps">): TeamAnchors {
  return Object.fromEntries(
    TEAMS.map((team): [Team, Point[]] => [
      team,
      mode.caps.filter((cap) => cap.team === team).map((cap): Point => [cap.x, cap.y]),
    ])
      .filter(([, points]) => points.length > 0)
      .map(([team, points]) => [team, centroid(points)]),
  );
}

export function startSide(map: Pick<ChartMap, "imageKm">, mode: Pick<ChartMode, "caps">, team: Team): CompassSide | null {
  const centres = teamAnchors(mode);
  const half = map.imageKm / 2;
  const other = centres[otherTeam(team)];
  const mirrored: Point | null = other ? [2 * half - other[0], 2 * half - other[1]] : null;
  const point = centres[team] ?? mirrored;
  if (!point) return null;
  const angle = (Math.atan2(point[0] - half, -(point[1] - half)) * 180) / Math.PI;
  return COMPASS[Math.round(((angle + 360) % 360) / 45) % 8] ?? null;
}

export function sideOfTeam(team: number | null | undefined, planTeam: Team): Side | "neutral" {
  if (team === -1 || team === null || team === undefined) return "neutral";
  return team === planTeam ? "ally" : "enemy";
}

export type CatalogLoadState = "loading" | CatalogState | "failed";

function errorText(error: unknown, fallback: string): string {
  if (typeof error === "string" && error.trim()) return error;
  if (error instanceof Error && error.message) return error.message;
  return fallback;
}

export class ChartCatalogStore {
  state = $state<CatalogLoadState>("loading");
  error = $state<string | null>(null);
  refreshing = $state(false);
  #index = $state.raw<CatalogIndex>(EMPTY_INDEX);
  #loading: Promise<void> | null = null;

  get index(): CatalogIndex {
    return this.#index;
  }

  get build(): number | null {
    return this.#index.build;
  }

  get maps(): ChartMap[] {
    return this.#index.maps;
  }

  get ships(): ChartShip[] {
    return this.#index.ships;
  }

  get layouts(): ChartLayout[] {
    return this.#index.layouts;
  }

  load(): Promise<void> {
    this.#loading ??= this.#fetch().finally(() => {
      this.#loading = null;
    });
    return this.#loading;
  }

  async #fetch(): Promise<void> {
    this.state = "loading";
    this.error = null;
    try {
      const catalog = await chartApi.catalog();
      this.#index = indexCatalog(catalog);
      this.state = catalog.state;
    } catch (error) {
      this.#index = EMPTY_INDEX;
      this.error = errorText(error, "The game data could not be read.");
      this.state = "failed";
    }
  }

  async refreshLayouts(): Promise<boolean> {
    if (this.refreshing) return false;
    this.refreshing = true;
    try {
      const layouts = await chartApi.refreshLayouts();
      this.#index = withLayouts(this.#index, layouts);
      return true;
    } catch {
      return false;
    } finally {
      this.refreshing = false;
    }
  }

  mapById(id: string | null | undefined): ChartMap | null {
    return mapById(this.#index, id);
  }

  modesOf(map: Pick<ChartMap, "id"> | null): ChartMode[] {
    return modesOf(this.#index, map);
  }

  modeOf(map: Pick<ChartMap, "id"> | null, modeId: string | null | undefined): ChartMode {
    return modeOf(this.#index, map, modeId);
  }

  seenModeCount(map: Pick<ChartMap, "id">): number {
    return seenModeCount(this.#index, map);
  }

  shipById(id: string | null | undefined): ChartShip | null {
    return shipById(this.#index, id);
  }

  searchShips(query: string, options: ShipSearch = {}): ChartShip[] {
    return searchShips(this.#index, query, options);
  }

  statsFor(element: ShipLike): ShipStats {
    return statsFor(this.#index, element);
  }

  rangeValue(element: BuiltShipLike, kindId: RangeKindId): number | null {
    return rangeValue(this.#index, element, kindId);
  }

  availableRanges(element: ShipLike): RangeKind[] {
    return availableRanges(this.#index, element);
  }

  speedOf(element: ShipLike): number {
    return speedOf(this.#index, element);
  }
}

export const chartCatalog = new ChartCatalogStore();
