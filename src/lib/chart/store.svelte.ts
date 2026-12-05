import { chartApi } from "./api";
import { chartCatalog, type ChartCatalogStore, type ChartMode } from "./catalog.svelte";
import {
  arrayOf,
  attachRoutesAtShips,
  hasFields,
  isBoolean,
  isColorKey,
  isDashKey,
  isFiniteNumber,
  isHeadKey,
  isInkColorKey,
  isInkStroke,
  isMarkerIcon,
  isPlanElement,
  isRecord,
  isShipClass,
  isSide,
  isString,
  isTextSize,
  literalOf,
  pinRoutes,
  type FieldGuards,
  type Guard,
} from "./elements";
import { uid } from "./geometry";
import { DEFAULT_SHIP_SIZE, isShipSize } from "./render";
import {
  LIBRARY_VERSION,
  type ChartMap,
  type ColorKey,
  type DashKey,
  type HeadKey,
  type InkColorKey,
  type Library,
  type MarkerIcon,
  type Page,
  type Plan,
  type PlanElement,
  type PlanGroup,
  type ShipClass,
  type Side,
  type Team,
  type TextSize,
} from "./types";

export const HISTORY_LIMIT = 150;
export const SAVE_DELAY_MS = 600;
export const SESSION_DELAY_MS = 350;
export const SESSION_KEY = "crowsnest.chartRoom.session";
export const RECENT_SHIP_LIMIT = 12;
export const DEFAULT_GROUP_NAME = "Plans";
export const UNTOUCHED_FILE_NOTE =
  "The Chart room opened empty. Your first change starts a new plans file and keeps a copy of the old one in the same folder.";
export const INVALID_LIBRARY_MESSAGE = `Your saved plans could not be read. ${UNTOUCHED_FILE_NOTE}`;

export type DrawTool = "arrow" | "curve" | "route" | "line" | "circle" | "area" | "text" | "marker";
export type ChartTool = "select" | "pan" | "ship" | "ruler" | "laser" | "ink" | "eraser" | DrawTool;

export const isDrawTool = literalOf<DrawTool>({
  arrow: true,
  curve: true,
  route: true,
  line: true,
  circle: true,
  area: true,
  text: true,
  marker: true,
});

export interface ShipDraft {
  side: Side;
  cls: ShipClass;
  shipId: string | null;
  oneShot: boolean;
  size: number;
}

export interface DrawStyle {
  color: ColorKey;
  width: number;
  dash: DashKey;
  head: HeadKey;
  marker: MarkerIcon;
  inkColor: InkColorKey;
  inkWidth: number;
  textSize: TextSize;
}

export interface ChartLayers {
  grid: boolean;
  caps: boolean;
  ranges: boolean;
  labels: boolean;
  enemies: boolean;
  ink: boolean;
  onion: boolean;
  scale: boolean;
}

export type LayerName = keyof ChartLayers;

export interface ChartPanels {
  library: boolean;
  inspector: boolean;
}

export type MapTone = "muted" | "natural";

export interface BattleInfo {
  mapId: string;
  modeId: string;
  mapName: string;
  modeLabel: string;
  matchType: string;
}

export interface ChartUi {
  planId: string | null;
  pageId: string | null;
  tool: ChartTool;
  lastDraw: DrawTool;
  draft: ShipDraft;
  style: DrawStyle;
  selection: string[];
  layers: ChartLayers;
  panels: ChartPanels;
  keepRulers: boolean;
  mapTone: MapTone;
  recentShips: string[];
  battle: BattleInfo | null;
  present: boolean;
  clipboard: PlanElement[] | null;
  query: string;
}

export type SaveState = "idle" | "saving" | "saved" | "failed";
export type LibraryStatus = "loading" | "ready";

export interface ChangeOptions {
  record?: boolean;
}

export type KeyValueStorage = Pick<Storage, "getItem" | "setItem">;

export const DEFAULT_DRAFT: ShipDraft = { side: "ally", cls: "dd", shipId: null, oneShot: false, size: DEFAULT_SHIP_SIZE };

export const DEFAULT_STYLE: DrawStyle = {
  color: "ink",
  width: 2.5,
  dash: "solid",
  head: "end",
  marker: "smoke",
  inkColor: "laser",
  inkWidth: 3,
  textSize: "md",
};

export const DEFAULT_LAYERS: ChartLayers = {
  grid: true,
  caps: true,
  ranges: true,
  labels: true,
  enemies: true,
  ink: true,
  onion: false,
  scale: true,
};

export const DEFAULT_PANELS: ChartPanels = { library: true, inspector: true };

export function defaultUi(): ChartUi {
  return {
    planId: null,
    pageId: null,
    tool: "select",
    lastDraw: "arrow",
    draft: DEFAULT_DRAFT,
    style: DEFAULT_STYLE,
    selection: [],
    layers: DEFAULT_LAYERS,
    panels: DEFAULT_PANELS,
    keepRulers: false,
    mapTone: "muted",
    recentShips: [],
    battle: null,
    present: false,
    clipboard: null,
    query: "",
  };
}

export function emptyLibrary(): Library {
  return {
    version: LIBRARY_VERSION,
    groups: [{ id: uid("g"), name: DEFAULT_GROUP_NAME, collapsed: false, planIds: [] }],
    plans: {},
    pages: {},
  };
}

export function topLevelPlans(library: Library): Plan[] {
  const grouped = new Set(library.groups.flatMap((group) => group.planIds));
  return Object.values(library.plans)
    .filter((plan) => !grouped.has(plan.id))
    .sort((a, b) => a.name.localeCompare(b.name));
}

export function planOrder(library: Library): string[] {
  const grouped = [...new Set(library.groups.flatMap((group) => group.planIds))].filter((id) => id in library.plans);
  return [...grouped, ...topLevelPlans(library).map((plan) => plan.id)];
}

export function withPlanFirstInGroup(library: Library, planId: string, groupId: string | null | undefined): Library {
  const target = library.groups.find((group) => group.id === groupId) ?? library.groups[0];
  if (!target) {
    return { ...library, groups: [{ id: uid("g"), name: DEFAULT_GROUP_NAME, collapsed: false, planIds: [planId] }] };
  }
  const groups = library.groups.map((group) =>
    group.id === target.id ? { ...group, planIds: [planId, ...group.planIds], collapsed: false } : group,
  );
  return { ...library, groups };
}

const isTeam = (value: unknown): value is Team => value === 0 || value === 1;
const isStringList = arrayOf(isString);
const isOptionalString = (value: unknown): value is string | undefined => value === undefined || isString(value);

const PAGE_FIELDS: FieldGuards<Page> = {
  id: isString,
  name: isString,
  clock: isString,
  notes: isOptionalString,
  elements: arrayOf(isPlanElement),
  ink: arrayOf(isInkStroke),
};

const PLAN_FIELDS: FieldGuards<Plan> = {
  id: isString,
  name: isString,
  mapId: isString,
  modeId: isString,
  team: isTeam,
  pageIds: isStringList,
  updatedAt: isFiniteNumber,
};

const GROUP_FIELDS: FieldGuards<PlanGroup> = {
  id: isString,
  name: isString,
  collapsed: isBoolean,
  planIds: isStringList,
};

export const isPage = (value: unknown): value is Page => isRecord(value) && hasFields(value, PAGE_FIELDS);
const isPlan = (value: unknown): value is Plan => isRecord(value) && hasFields(value, PLAN_FIELDS);
const isGroup = (value: unknown): value is PlanGroup => isRecord(value) && hasFields(value, GROUP_FIELDS);

function recordOf<T extends { id: string }>(value: unknown, guard: Guard<T>): Record<string, T> | null {
  if (!isRecord(value)) return null;
  const entries = Object.entries(value);
  const valid = entries.filter((entry): entry is [string, T] => guard(entry[1]) && entry[1].id === entry[0]);
  return valid.length === entries.length ? Object.fromEntries(valid) : null;
}

export function parseLibrary(value: unknown): Library | null {
  if (!isRecord(value) || value.version !== LIBRARY_VERSION || !arrayOf(isGroup)(value.groups)) return null;
  const plans = recordOf(value.plans, isPlan);
  const pages = recordOf(value.pages, isPage);
  if (!plans || !pages) return null;
  const pagesResolve = Object.values(plans).every(
    (plan) => plan.pageIds.length > 0 && plan.pageIds.every((id) => id in pages),
  );
  const plansResolve = value.groups.every((group) => group.planIds.every((id) => id in plans));
  if (!pagesResolve || !plansResolve) return null;
  const groups = value.groups.length ? value.groups : emptyLibrary().groups;
  return { version: LIBRARY_VERSION, groups, plans, pages };
}

export function withAttachedRoutes(library: Library): Library {
  const pages = Object.fromEntries(
    Object.entries(library.pages).map(([id, page]) => [
      id,
      { ...page, elements: pinRoutes(attachRoutesAtShips(page.elements)) },
    ]),
  );
  return { ...library, pages };
}

interface Session {
  planId: string | null;
  pageId: string | null;
  layers: ChartLayers;
  panels: ChartPanels;
  style: DrawStyle;
  mapTone: MapTone;
  keepRulers: boolean;
  recentShips: string[];
  draft: ShipDraft;
}

const SESSION_FIELDS: readonly (keyof Session)[] = [
  "planId",
  "pageId",
  "layers",
  "panels",
  "style",
  "mapTone",
  "keepRulers",
  "recentShips",
  "draft",
];

const isMapTone = literalOf<MapTone>({ muted: true, natural: true });
const isNullableString = (value: unknown): value is string | null => value === null || isString(value);

const STYLE_FIELDS: FieldGuards<DrawStyle> = {
  color: isColorKey,
  width: isFiniteNumber,
  dash: isDashKey,
  head: isHeadKey,
  marker: isMarkerIcon,
  inkColor: isInkColorKey,
  inkWidth: isFiniteNumber,
  textSize: isTextSize,
};

const LAYER_FIELDS: FieldGuards<ChartLayers> = {
  grid: isBoolean,
  caps: isBoolean,
  ranges: isBoolean,
  labels: isBoolean,
  enemies: isBoolean,
  ink: isBoolean,
  onion: isBoolean,
  scale: isBoolean,
};

const PANEL_FIELDS: FieldGuards<ChartPanels> = { library: isBoolean, inspector: isBoolean };

const DRAFT_FIELDS: FieldGuards<ShipDraft> = {
  side: isSide,
  cls: isShipClass,
  shipId: isNullableString,
  oneShot: isBoolean,
  size: isShipSize,
};

function readFields<T extends object>(defaults: T, guards: FieldGuards<T>, value: unknown): T {
  if (!isRecord(value)) return defaults;
  const checks: Readonly<Record<string, Guard<unknown>>> = guards;
  const merged = Object.fromEntries(
    Object.entries(defaults).map(([key, fallback]) => {
      const candidate = value[key];
      return [key, checks[key]?.(candidate) ? candidate : fallback];
    }),
  );
  return { ...defaults, ...merged };
}

function readValue<T>(value: unknown, guard: Guard<T>, fallback: T): T {
  return guard(value) ? value : fallback;
}

export function readSession(storage: KeyValueStorage | null): Session {
  const raw = readStored(storage);
  const fallback = defaultUi();
  return {
    planId: readValue(raw.planId, isNullableString, null),
    pageId: readValue(raw.pageId, isNullableString, null),
    layers: readFields(DEFAULT_LAYERS, LAYER_FIELDS, raw.layers),
    panels: readFields(DEFAULT_PANELS, PANEL_FIELDS, raw.panels),
    style: readFields(DEFAULT_STYLE, STYLE_FIELDS, raw.style),
    mapTone: readValue(raw.mapTone, isMapTone, fallback.mapTone),
    keepRulers: readValue(raw.keepRulers, isBoolean, fallback.keepRulers),
    recentShips: readValue(raw.recentShips, isStringList, fallback.recentShips).slice(0, RECENT_SHIP_LIMIT),
    draft: readFields(DEFAULT_DRAFT, DRAFT_FIELDS, raw.draft),
  };
}

function readStored(storage: KeyValueStorage | null): Record<string, unknown> {
  try {
    const parsed: unknown = JSON.parse(storage?.getItem(SESSION_KEY) ?? "{}");
    return isRecord(parsed) ? parsed : {};
  } catch {
    return {};
  }
}

function sessionOf(ui: ChartUi): Session {
  return {
    planId: ui.planId,
    pageId: ui.pageId,
    layers: ui.layers,
    panels: ui.panels,
    style: ui.style,
    mapTone: ui.mapTone,
    keepRulers: ui.keepRulers,
    recentShips: ui.recentShips,
    draft: ui.draft,
  };
}

function writeStored(storage: KeyValueStorage, value: string): boolean {
  try {
    storage.setItem(SESSION_KEY, value);
    return true;
  } catch {
    return false;
  }
}

function browserStorage(): KeyValueStorage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

function errorText(error: unknown): string {
  if (typeof error === "string" && error.trim()) return error;
  if (error instanceof Error && error.message) return error.message;
  return "Unknown error.";
}

export interface ChartStoreOptions {
  catalog?: ChartCatalogStore;
  storage?: KeyValueStorage | null;
}

export interface AddOptions {
  select?: boolean;
}

export type ElementUpdate = (element: PlanElement) => PlanElement;
export type PageUpdate = (page: Page, library: Library) => Page;
export type LibraryUpdate = (library: Library) => Library;

export class ChartStore {
  readonly catalog: ChartCatalogStore;
  status = $state<LibraryStatus>("loading");
  loadError = $state<string | null>(null);
  saveState = $state<SaveState>("idle");
  #library = $state.raw<Library>(emptyLibrary());
  #ui = $state.raw<ChartUi>(defaultUi());
  #past = $state.raw<Library[]>([]);
  #future = $state.raw<Library[]>([]);
  #gestureBase: Library | null = null;
  #revision = 0;
  #savedRevision = 0;
  #setAsideOnSave = false;
  #saving: Promise<void> | null = null;
  #saveTimer: ReturnType<typeof setTimeout> | null = null;
  #sessionTimer: ReturnType<typeof setTimeout> | null = null;
  readonly #storage: KeyValueStorage | null;

  constructor(options: ChartStoreOptions = {}) {
    this.catalog = options.catalog ?? chartCatalog;
    this.#storage = options.storage === undefined ? browserStorage() : options.storage;
    this.#ui = { ...defaultUi(), ...readSession(this.#storage) };
  }

  get library(): Library {
    return this.#library;
  }

  get ui(): ChartUi {
    return this.#ui;
  }

  get past(): Library[] {
    return this.#past;
  }

  get future(): Library[] {
    return this.#future;
  }

  get canUndo(): boolean {
    return this.#past.length > 0;
  }

  get canRedo(): boolean {
    return this.#future.length > 0;
  }

  get plan(): Plan | null {
    const id = this.#ui.planId;
    return id ? (this.#library.plans[id] ?? null) : null;
  }

  get page(): Page | null {
    const id = this.#ui.pageId;
    return id ? (this.#library.pages[id] ?? null) : null;
  }

  get elements(): PlanElement[] {
    return this.page?.elements ?? [];
  }

  get selected(): PlanElement[] {
    const ids = new Set(this.#ui.selection);
    return this.elements.filter((element) => ids.has(element.id));
  }

  get currentMap(): ChartMap | null {
    return this.catalog.mapById(this.plan?.mapId);
  }

  get currentMode(): ChartMode {
    return this.catalog.modeOf(this.currentMap, this.plan?.modeId);
  }

  elementById(id: string): PlanElement | null {
    return this.elements.find((element) => element.id === id) ?? null;
  }

  async load(): Promise<void> {
    const { library, error } = await this.#read();
    this.#library = library;
    this.loadError = error;
    this.#setAsideOnSave = error !== null;
    this.#cancelSave();
    this.#savedRevision = this.#revision;
    this.saveState = "idle";
    this.#past = [];
    this.#future = [];
    this.#gestureBase = null;
    this.#repairUi();
    this.status = "ready";
  }

  async #read(): Promise<{ library: Library; error: string | null }> {
    try {
      const raw = await chartApi.library();
      if (raw === null || raw === undefined) return { library: emptyLibrary(), error: null };
      const parsed = parseLibrary(raw);
      return parsed
        ? { library: withAttachedRoutes(parsed), error: null }
        : { library: emptyLibrary(), error: INVALID_LIBRARY_MESSAGE };
    } catch (error) {
      return {
        library: emptyLibrary(),
        error: `Your saved plans could not be loaded: ${errorText(error)} ${UNTOUCHED_FILE_NOTE}`,
      };
    }
  }

  dismissLoadError(): void {
    this.loadError = null;
  }

  setUi(patch: Partial<ChartUi>): void {
    this.#ui = { ...this.#ui, ...patch };
    if (SESSION_FIELDS.some((key) => key in patch)) this.#scheduleSession();
  }

  change(update: LibraryUpdate, options: ChangeOptions = {}): void {
    const current = this.#library;
    const next = update(current);
    if (next === current) return;
    if ((options.record ?? true) && this.#gestureBase === null) {
      this.#past = [...this.#past, current].slice(-HISTORY_LIMIT);
      this.#future = [];
    }
    this.#library = next;
    this.#scheduleSave();
  }

  begin(): void {
    this.#gestureBase ??= this.#library;
  }

  end(): void {
    const base = this.#gestureBase;
    this.#gestureBase = null;
    if (base && base !== this.#library) {
      this.#past = [...this.#past, base].slice(-HISTORY_LIMIT);
      this.#future = [];
    }
  }

  undo(): boolean {
    const previous = this.#past.at(-1);
    if (!previous) return false;
    this.#gestureBase = null;
    this.#future = [this.#library, ...this.#future];
    this.#past = this.#past.slice(0, -1);
    this.#library = previous;
    this.#repairUi();
    this.#scheduleSave();
    return true;
  }

  redo(): boolean {
    const next = this.#future[0];
    if (!next) return false;
    this.#gestureBase = null;
    this.#past = [...this.#past, this.#library].slice(-HISTORY_LIMIT);
    this.#future = this.#future.slice(1);
    this.#library = next;
    this.#repairUi();
    this.#scheduleSave();
    return true;
  }

  #repairUi(): void {
    const library = this.#library;
    const wanted = this.#ui.planId ? library.plans[this.#ui.planId] : undefined;
    const firstId = planOrder(library)[0];
    const plan = wanted ?? (firstId ? library.plans[firstId] : undefined);
    const pageId =
      plan && this.#ui.pageId && plan.pageIds.includes(this.#ui.pageId) ? this.#ui.pageId : (plan?.pageIds[0] ?? null);
    const page = pageId ? library.pages[pageId] : undefined;
    const ids = new Set(page?.elements.map((element) => element.id));
    this.setUi({
      planId: plan?.id ?? null,
      pageId,
      selection: this.#ui.selection.filter((id) => ids.has(id)),
    });
  }

  editPage(update: PageUpdate, options: ChangeOptions = {}): void {
    const pageId = this.#ui.pageId;
    if (!pageId) return;
    this.change((library) => {
      const target = library.pages[pageId];
      if (!target) return library;
      const next = update(target, library);
      if (next === target) return library;
      return { ...library, pages: { ...library.pages, [pageId]: { ...next, elements: pinRoutes(next.elements) } } };
    }, options);
  }

  updateElements(ids: readonly string[], update: ElementUpdate, options: ChangeOptions = {}): void {
    const idSet = new Set(ids);
    this.editPage((target) => {
      if (!target.elements.some((element) => idSet.has(element.id))) return target;
      return { ...target, elements: target.elements.map((element) => (idSet.has(element.id) ? update(element) : element)) };
    }, options);
  }

  removeElements(ids: readonly string[]): void {
    const idSet = new Set(ids);
    this.editPage((target) => {
      if (!target.elements.some((element) => idSet.has(element.id))) return target;
      return { ...target, elements: target.elements.filter((element) => !idSet.has(element.id)) };
    });
    this.setUi({ selection: this.#ui.selection.filter((id) => !idSet.has(id)) });
  }

  addElements(list: readonly PlanElement[], options: AddOptions = {}): void {
    if (!list.length) return;
    this.editPage((target) => ({ ...target, elements: [...target.elements, ...list] }));
    if (options.select ?? true) this.setUi({ selection: list.map((element) => element.id) });
  }

  openPlan(planId: string, pageId: string | null = null): void {
    const target = this.#library.plans[planId];
    if (!target) return;
    this.setUi({ planId, pageId: pageId ?? target.pageIds[0] ?? null, selection: [] });
  }

  openPage(pageId: string): void {
    this.setUi({ pageId, selection: [] });
  }

  #scheduleSave(): void {
    this.#revision += 1;
    this.saveState = "saving";
    this.#cancelSave();
    this.#saveTimer = setTimeout(() => {
      this.#saveTimer = null;
      void this.flush();
    }, SAVE_DELAY_MS);
  }

  #cancelSave(): void {
    if (this.#saveTimer === null) return;
    clearTimeout(this.#saveTimer);
    this.#saveTimer = null;
  }

  async flush(): Promise<void> {
    this.#cancelSave();
    while (this.#saving) await this.#saving;
    if (this.#revision === this.#savedRevision) return;
    const write = this.#write(this.#library, this.#revision);
    this.#saving = write;
    try {
      await write;
    } finally {
      this.#saving = null;
    }
  }

  async #write(library: Library, revision: number): Promise<void> {
    this.saveState = "saving";
    try {
      await chartApi.saveLibrary(library, this.#setAsideOnSave);
      this.#setAsideOnSave = false;
      this.#savedRevision = revision;
      if (revision === this.#revision) this.saveState = "saved";
    } catch {
      if (revision === this.#revision) this.saveState = "failed";
    }
  }

  #scheduleSession(): void {
    if (!this.#storage) return;
    if (this.#sessionTimer !== null) clearTimeout(this.#sessionTimer);
    this.#sessionTimer = setTimeout(() => {
      this.#sessionTimer = null;
      this.#writeSession();
    }, SESSION_DELAY_MS);
  }

  #writeSession(): void {
    if (this.#storage) writeStored(this.#storage, JSON.stringify(sessionOf(this.#ui)));
  }
}

export const chart = new ChartStore();
