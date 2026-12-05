import { clearRulers, startTween } from "./board.svelte";
import { otherTeam, teamAnchors } from "./catalog.svelte";
import { centreOf, cloneElements, mirrored, rotatedAbout, translated, type MirrorFlip } from "./elements";
import { clampShipSize, DEFAULT_HEADING, DEFAULT_SHIP_SIZE } from "./render";
import { clamp, uid } from "./geometry";
import {
  chart,
  isDrawTool,
  planOrder,
  RECENT_SHIP_LIMIT,
  type ChartStore,
  type ChartTool,
  type DrawStyle,
  type LayerName,
  type ShipDraft,
  withPlanFirstInGroup,
} from "./store.svelte";
import type {
  Library,
  Page,
  Plan,
  PlanElement,
  PlanGroup,
  Point,
  RangeKindId,
  ShipClass,
  ShipElement,
  Side,
  Team,
} from "./types";
import { toasts, type ToastRequest } from "../toast.svelte";

export interface ActionEffects {
  toast: (request: ToastRequest) => void;
  startTween: (previous: PlanElement[], duration?: number) => void;
  clearRulers: () => void;
}

const BOARD_EFFECTS: ActionEffects = {
  toast: (request) => {
    toasts.show(request);
  },
  startTween,
  clearRulers,
};

export type ShipPatch = Partial<Omit<ShipElement, "id" | "kind">>;
export type PagePatch = Partial<Omit<Page, "id">>;
export type PlanPatch = Partial<Omit<Plan, "id">>;
export type GroupPatch = Partial<Omit<PlanGroup, "id">>;
export type NewPageKind = "blank" | "next" | "copy" | "copy-ink";
export type ClearKind = "plan" | "ink" | "all";
export type Drawing = Exclude<PlanElement, ShipElement>;

export interface NewPlan {
  name: string;
  mapId: string;
  modeId: string;
  team: Team;
  groupId?: string | null;
}

export interface PlanSetup {
  mapId?: string;
  modeId?: string;
  team?: Team;
}

export const PASTE_OFFSET_KM = 0.7;
export const FLEET_SIZE = 7;
export const PAGE_STEP_SECONDS = 90;
export const START_CLOCK = "20:00";
export const FIRST_PAGE_NAME = "Spawn";

const NEW_PAGE_TITLES: Record<NewPageKind, string> = {
  blank: "Blank page added",
  next: "Next phase added with the ships where they are",
  copy: "Page duplicated without ink",
  "copy-ink": "Page duplicated with its ink",
};

const CLEAR_TITLES: Record<ClearKind, string> = {
  plan: "Plan cleared, ink kept",
  ink: "Ink cleared",
  all: "Page cleared",
};

const STYLE_TARGETS: Record<Drawing["kind"], readonly (keyof DrawStyle)[]> = {
  route: ["color", "width", "dash", "head"],
  arrow: ["color", "width", "dash", "head"],
  circle: ["color", "width", "dash"],
  area: ["color", "dash"],
  text: ["color"],
  marker: ["color"],
};

const isDrawing = (element: PlanElement): element is Drawing => element.kind !== "ship";

function restyled(element: Drawing, patch: Partial<DrawStyle>): Drawing {
  const color = patch.color ?? element.color;
  switch (element.kind) {
    case "route":
    case "arrow":
      return {
        ...element,
        color,
        width: patch.width ?? element.width,
        dash: patch.dash ?? element.dash,
        head: patch.head ?? element.head,
      };
    case "circle":
      return { ...element, color, width: patch.width ?? element.width, dash: patch.dash ?? element.dash };
    case "area":
      return { ...element, color, dash: patch.dash ?? element.dash };
    case "text":
    case "marker":
      return { ...element, color };
  }
}

function styleApplies(element: Drawing, patch: Partial<DrawStyle>): boolean {
  return STYLE_TARGETS[element.kind].some((key) => patch[key] !== undefined);
}

export { normalHeading } from "./elements";

export function clockMinus(clock: string | null | undefined, seconds: number): string {
  const [minutes = 0, rest = 0] = (clock ?? START_CLOCK).split(":").map(Number);
  const total = Math.max(0, minutes * 60 + rest - seconds);
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

export function rosterOf(count: number): ShipClass[] {
  const dd = Math.round((count * 2) / 7);
  const bb = Math.round((count * 2) / 7);
  return [
    ...Array.from({ length: dd }, (): ShipClass => "dd"),
    ...Array.from({ length: count - dd - bb }, (): ShipClass => "ca"),
    ...Array.from({ length: bb }, (): ShipClass => "bb"),
  ];
}

export function newShip(side: Side, cls: ShipClass, point: Point, size = DEFAULT_SHIP_SIZE): ShipElement {
  return {
    id: uid("s"),
    kind: "ship",
    side,
    cls,
    shipId: null,
    label: "",
    heading: DEFAULT_HEADING,
    x: point[0],
    y: point[1],
    rings: [],
    size,
    build: "concealed",
    state: "active",
  };
}

export function fleetAround(side: Side, centre: Point, span: number, size = DEFAULT_SHIP_SIZE): ShipElement[] {
  const roster = rosterOf(FLEET_SIZE);
  const spacing = roster.length > 7 ? 1 : 1.3;
  return roster.map((cls, index) => {
    const row = cls === "dd" ? 1.2 : cls === "bb" ? -1.1 : 0;
    const peers = roster.filter((other) => other === cls).length;
    const rank = roster.slice(0, index).filter((other) => other === cls).length;
    const across = (rank - (peers - 1) / 2) * spacing;
    const point: Point = [clamp(centre[0] + row * 1.3, 0, span), clamp(centre[1] + across * 1.3, 0, span)];
    return newShip(side, cls, point, size);
  });
}

function omit<T>(record: Record<string, T>, keys: readonly string[]): Record<string, T> {
  return Object.fromEntries(Object.entries(record).filter(([key]) => !keys.includes(key)));
}

function blankPage(name: string): Page {
  return { id: uid("p"), name, clock: START_CLOCK, elements: [], ink: [] };
}


export function createChartActions(store: ChartStore, effects: ActionEffects = BOARD_EFFECTS) {
  const catalog = store.catalog;
  const undoAction = { label: "Undo", run: () => store.undo() };

  function setTool(tool: ChartTool): void {
    store.setUi(isDrawTool(tool) ? { tool, lastDraw: tool } : { tool });
  }

  function setDraft(patch: Partial<ShipDraft>): void {
    store.setUi({ draft: { ...store.ui.draft, ...patch } });
  }

  function armShip(side: Side, cls: ShipClass, shipId: string | null = null, oneShot = true): void {
    store.setUi({ tool: "ship", draft: { ...store.ui.draft, side, cls, shipId, oneShot } });
  }

  function deleteSelection(): boolean {
    const ids = store.ui.selection;
    if (!ids.length) return false;
    store.removeElements(ids);
    return true;
  }

  function duplicateSelection(offset = PASTE_OFFSET_KM): void {
    const list = store.selected;
    if (!list.length) return;
    store.addElements(cloneElements(list, offset, offset), { select: true });
  }

  function copySelection(cut = false): boolean {
    const list = store.selected;
    if (!list.length) return false;
    store.setUi({ clipboard: list });
    if (cut) store.removeElements(list.map((element) => element.id));
    effects.toast({
      title: cut ? "Cut" : "Copied",
      body: `${list.length} ${list.length === 1 ? "item" : "items"}. Paste on any page or plan with Ctrl+V.`,
    });
    return true;
  }

  function paste(at: Point | null = null): boolean {
    const clip = store.ui.clipboard;
    const centre = clip?.length ? centreOf(clip) : null;
    if (!clip || !centre) return false;
    const target = at ?? [centre[0] + PASTE_OFFSET_KM, centre[1] + PASTE_OFFSET_KM];
    store.addElements(cloneElements(clip, target[0] - centre[0], target[1] - centre[1]), { select: true });
    return true;
  }

  function selectAll(): void {
    store.setUi({ selection: store.elements.map((element) => element.id) });
  }

  function nudge(dx: number, dy: number): boolean {
    const ids = store.ui.selection;
    if (!ids.length) return false;
    store.updateElements(ids, (element) => translated(element, dx, dy));
    return true;
  }

  function updateShips(ids: readonly string[], update: (ship: ShipElement) => ShipElement): void {
    store.updateElements(ids, (element) => (element.kind === "ship" ? update(element) : element));
  }

  function rotateSelection(delta: number): boolean {
    const list = store.selected;
    const centre = centreOf(list);
    if (!centre || !list.some((element) => element.kind === "ship")) return false;
    store.updateElements(
      list.map((element) => element.id),
      (element) => rotatedAbout(element, centre, delta),
    );
    return true;
  }

  function mirrorSelection(flip: MirrorFlip): boolean {
    const list = store.selected;
    const span = store.currentMap?.imageKm;
    if (!list.length || !span) return false;
    store.addElements(
      cloneElements(list).map((element) => mirrored(element, flip, span)),
      { select: true },
    );
    effects.toast({
      title: "Mirrored copy added",
      body: flip === "topBottom" ? "It sits on the other half of the map, top to bottom." : "It sits on the other half of the map, left to right.",
      action: undoAction,
    });
    return true;
  }

  function sizeAllShips(size: number): void {
    const current = store.plan;
    const next = clampShipSize(size);
    setDraft({ size: next });
    if (!current) return;
    store.change((library) => {
      const pages = Object.fromEntries(
        current.pageIds.flatMap((pageId) => {
          const page = library.pages[pageId];
          if (!page) return [];
          const elements = page.elements.map((element) => (element.kind === "ship" ? { ...element, size: next } : element));
          return [[pageId, { ...page, elements }]];
        }),
      );
      return { ...library, pages: { ...library.pages, ...pages } };
    });
    effects.toast({
      title: `Every ship is now size ${next}`,
      body: "On every page of this plan. New ships start at this size too.",
      action: undoAction,
    });
  }

  function patchShips(ids: readonly string[], patch: ShipPatch): void {
    updateShips(ids, (ship) => ({ ...ship, ...patch }));
  }

  function toggleRing(ids: readonly string[], kind: RangeKindId): void {
    const ships = store.elements.filter(
      (element): element is ShipElement => element.kind === "ship" && ids.includes(element.id),
    );
    const allOn = ships.every((ship) => ship.rings.includes(kind));
    updateShips(
      ships.map((ship) => ship.id),
      (ship) => ({
        ...ship,
        rings: allOn ? ship.rings.filter((ring) => ring !== kind) : [...new Set([...ship.rings, kind])],
      }),
    );
  }

  function rememberShip(shipId: string): void {
    const recent = [shipId, ...store.ui.recentShips.filter((id) => id !== shipId)];
    store.setUi({ recentShips: recent.slice(0, RECENT_SHIP_LIMIT) });
  }

  function assignShip(id: string, shipId: string): void {
    const ship = catalog.shipById(shipId);
    if (!ship) return;
    const available = new Set(catalog.availableRanges({ shipId, cls: ship.cls }).map((kind) => kind.id));
    updateShips([id], (element) => ({
      ...element,
      shipId,
      cls: ship.cls,
      rings: element.rings.filter((kind) => available.has(kind)),
    }));
    rememberShip(shipId);
  }

  function setStyle(patch: Partial<DrawStyle>): void {
    store.setUi({ style: { ...store.ui.style, ...patch } });
    const applicable = store.selected.filter(isDrawing).filter((element) => styleApplies(element, patch));
    if (!applicable.length) return;
    store.updateElements(
      applicable.map((element) => element.id),
      (element) => (isDrawing(element) ? restyled(element, patch) : element),
    );
  }

  function toggleLayer(name: LayerName): void {
    store.setUi({ layers: { ...store.ui.layers, [name]: !store.ui.layers[name] } });
  }

  function addFleet(side: Side): void {
    const current = store.plan;
    const map = store.currentMap;
    if (!current || !map || !store.page) return;
    const size = map.imageKm;
    const team = side === "ally" ? current.team : otherTeam(current.team);
    const centres = teamAnchors(store.currentMode);
    const opposite = centres[otherTeam(team)];
    const fallback: Point = side === "ally" ? [size * 0.25, size * 0.25] : [size * 0.75, size * 0.75];
    const mirrored: Point | null = opposite ? [size - opposite[0], size - opposite[1]] : null;
    const centre = centres[team] ?? mirrored ?? fallback;
    store.addElements(fleetAround(side, centre, size, store.ui.draft.size), { select: true });
  }

  function newPage(kind: NewPageKind = "next"): void {
    const current = store.plan;
    const source = store.page;
    if (!current || !source) return;
    const index = current.pageIds.indexOf(source.id);
    const ships = source.elements.filter((element) => element.kind === "ship");
    const keep = kind === "blank" ? [] : kind === "next" ? ships : source.elements;
    const names: Record<NewPageKind, string> = {
      blank: `Page ${index + 2}`,
      next: `Phase ${index + 2}`,
      copy: `${source.name} copy`,
      "copy-ink": `${source.name} copy`,
    };
    const entry: Page = {
      id: uid("p"),
      name: names[kind],
      clock: kind === "next" ? clockMinus(source.clock, PAGE_STEP_SECONDS) : source.clock,
      elements: keep,
      ink: kind === "copy-ink" ? source.ink : [],
    };
    store.change((library) => {
      const target = library.plans[current.id];
      if (!target) return library;
      const pageIds = [...target.pageIds.slice(0, index + 1), entry.id, ...target.pageIds.slice(index + 1)];
      return {
        ...library,
        pages: { ...library.pages, [entry.id]: entry },
        plans: { ...library.plans, [current.id]: { ...target, pageIds, updatedAt: Date.now() } },
      };
    });
    store.openPage(entry.id);
    effects.toast({ title: NEW_PAGE_TITLES[kind], body: "", action: undoAction });
  }

  function clearPage(what: ClearKind = "plan"): void {
    const target = store.page;
    if (!target) return;
    const empty =
      what === "ink"
        ? !target.ink.length
        : what === "plan"
          ? !target.elements.length
          : !target.ink.length && !target.elements.length;
    if (empty) {
      effects.toast({ title: "Nothing to clear", body: "" });
      return;
    }
    store.editPage((entry) => ({
      ...entry,
      elements: what === "ink" ? entry.elements : [],
      ink: what === "plan" ? entry.ink : [],
    }));
    store.setUi({ selection: [] });
    effects.clearRulers();
    effects.toast({ title: CLEAR_TITLES[what], body: "", action: undoAction });
  }

  function deletePage(pageId: string | null = store.ui.pageId): void {
    const current = store.plan;
    if (!current || !pageId) return;
    if (current.pageIds.length === 1) {
      clearPage("all");
      return;
    }
    const index = current.pageIds.indexOf(pageId);
    const name = store.library.pages[pageId]?.name ?? "Page";
    const remaining = current.pageIds.filter((id) => id !== pageId);
    store.change((library) => {
      const target = library.plans[current.id];
      if (!target) return library;
      return {
        ...library,
        pages: omit(library.pages, [pageId]),
        plans: { ...library.plans, [current.id]: { ...target, pageIds: remaining } },
      };
    });
    const next = remaining[Math.max(0, index - 1)];
    if (next) store.openPage(next);
    effects.toast({ title: `${name} deleted`, body: "", action: undoAction });
  }

  function updatePage(pageId: string, patch: PagePatch): void {
    store.change((library) => {
      const target = library.pages[pageId];
      return target ? { ...library, pages: { ...library.pages, [pageId]: { ...target, ...patch } } } : library;
    });
  }

  function movePage(pageId: string, delta: number): void {
    const current = store.plan;
    if (!current) return;
    const index = current.pageIds.indexOf(pageId);
    const next = clamp(index + delta, 0, current.pageIds.length - 1);
    if (index < 0 || next === index) return;
    store.change((library) => {
      const target = library.plans[current.id];
      if (!target) return library;
      const rest = target.pageIds.filter((id) => id !== pageId);
      const pageIds = [...rest.slice(0, next), pageId, ...rest.slice(next)];
      return { ...library, plans: { ...library.plans, [current.id]: { ...target, pageIds } } };
    });
  }

  function gotoPage(delta: number, options: { tween?: boolean } = {}): boolean {
    const current = store.plan;
    if (!current) return false;
    const index = store.ui.pageId ? current.pageIds.indexOf(store.ui.pageId) : -1;
    const next = current.pageIds[index + delta];
    if (!next) return false;
    const previous = store.elements;
    store.openPage(next);
    if (options.tween ?? true) effects.startTween(previous, store.ui.present ? 750 : 420);
    return true;
  }

  function showPage(pageId: string): void {
    const current = store.plan;
    if (!current) return;
    const previous = store.elements;
    const from = store.ui.pageId ? current.pageIds.indexOf(store.ui.pageId) : -1;
    const to = current.pageIds.indexOf(pageId);
    store.openPage(pageId);
    if (Math.abs(from - to) === 1) effects.startTween(previous, 420);
  }

  function createPlan(request: NewPlan): string | null {
    const map = catalog.mapById(request.mapId);
    if (!map) return null;
    const mode = catalog.modeOf(map, request.modeId);
    const planId = uid("plan");
    const page = blankPage(FIRST_PAGE_NAME);
    const plan: Plan = {
      id: planId,
      name: request.name || `${map.name} · ${mode.label}`,
      mapId: map.id,
      modeId: mode.id,
      team: request.team,
      pageIds: [page.id],
      updatedAt: Date.now(),
    };
    store.change((library) =>
      withPlanFirstInGroup(
        { ...library, pages: { ...library.pages, [page.id]: page }, plans: { ...library.plans, [planId]: plan } },
        planId,
        request.groupId,
      ),
    );
    store.openPlan(planId);
    return planId;
  }

  function updatePlan(planId: string, patch: PlanPatch): void {
    store.change((library) => {
      const target = library.plans[planId];
      if (!target) return library;
      return { ...library, plans: { ...library.plans, [planId]: { ...target, ...patch, updatedAt: Date.now() } } };
    });
  }

  function duplicatePlan(planId: string): void {
    const source = store.library.plans[planId];
    if (!source) return;
    const copyId = uid("plan");
    const copies = source.pageIds.flatMap((id) => {
      const page = store.library.pages[id];
      return page ? [{ ...page, id: uid("p") }] : [];
    });
    const copy: Plan = {
      ...source,
      id: copyId,
      name: `${source.name} copy`,
      pageIds: copies.map((page) => page.id),
      updatedAt: Date.now(),
    };
    store.change((library) => {
      const groups = library.groups.map((group) => {
        const at = group.planIds.indexOf(planId);
        if (at < 0) return group;
        return { ...group, planIds: [...group.planIds.slice(0, at + 1), copyId, ...group.planIds.slice(at + 1)] };
      });
      const pages = { ...library.pages, ...Object.fromEntries(copies.map((page) => [page.id, page])) };
      return { ...library, groups, pages, plans: { ...library.plans, [copyId]: copy } };
    });
    store.openPlan(copyId);
    effects.toast({ title: "Plan duplicated", body: "Every page came along, ink included.", action: undoAction });
  }

  function deletePlan(planId: string): void {
    const source = store.library.plans[planId];
    if (!source) return;
    store.change((library) => {
      const plans = omit(library.plans, [planId]);
      const pages = omit(library.pages, source.pageIds);
      const groups = library.groups.map((group) => ({ ...group, planIds: group.planIds.filter((id) => id !== planId) }));
      const rest: Library = { ...library, plans, pages, groups };
      if (Object.keys(plans).length) return rest;
      const page = blankPage(FIRST_PAGE_NAME);
      const fresh: Plan = {
        id: uid("plan"),
        name: "Untitled plan",
        mapId: source.mapId,
        modeId: source.modeId,
        team: 0,
        pageIds: [page.id],
        updatedAt: Date.now(),
      };
      const [first, ...others] = groups;
      return {
        ...rest,
        pages: { ...pages, [page.id]: page },
        plans: { [fresh.id]: fresh },
        groups: first ? [{ ...first, planIds: [...first.planIds, fresh.id] }, ...others] : groups,
      };
    });
    if (store.ui.planId === planId) {
      const first = planOrder(store.library)[0];
      if (first) store.openPlan(first);
    }
    effects.toast({
      title: `${source.name} deleted`,
      body: "",
      action: {
        label: "Undo",
        run: () => {
          store.undo();
          store.openPlan(planId);
        },
      },
    });
  }

  function movePlan(planId: string, groupId: string | null, beforeId: string | null = null): void {
    store.change((library) => {
      if (groupId === null) {
        if (!library.groups.some((group) => group.planIds.includes(planId))) return library;
        const groups = library.groups.map((group) =>
          group.planIds.includes(planId) ? { ...group, planIds: group.planIds.filter((id) => id !== planId) } : group,
        );
        return { ...library, groups };
      }
      if (!library.groups.some((group) => group.id === groupId)) return library;
      const groups = library.groups.map((group) => {
        const rest = group.planIds.filter((id) => id !== planId);
        if (group.id !== groupId) return { ...group, planIds: rest };
        const at = beforeId ? rest.indexOf(beforeId) : -1;
        const planIds = at < 0 ? [...rest, planId] : [...rest.slice(0, at), planId, ...rest.slice(at)];
        return { ...group, planIds, collapsed: false };
      });
      return { ...library, groups };
    });
  }

  function createGroup(name = "New group"): string {
    const id = uid("g");
    store.change((library) => ({ ...library, groups: [...library.groups, { id, name, collapsed: false, planIds: [] }] }));
    return id;
  }

  function updateGroup(groupId: string, patch: GroupPatch, record = true): void {
    store.change(
      (library) => ({
        ...library,
        groups: library.groups.map((group) => (group.id === groupId ? { ...group, ...patch } : group)),
      }),
      { record },
    );
  }

  function deleteGroup(groupId: string): void {
    const group = store.library.groups.find((entry) => entry.id === groupId);
    if (!group) return;
    if (store.library.groups.length === 1) {
      effects.toast({ title: "Keep one group", body: "New plans go into a group, so the list always keeps one.", tone: "error" });
      return;
    }
    store.change((library) => {
      const [first, ...others] = library.groups.filter((entry) => entry.id !== groupId);
      if (!first) return library;
      return { ...library, groups: [{ ...first, planIds: [...first.planIds, ...group.planIds] }, ...others] };
    });
    const receiver = store.library.groups[0]?.name ?? "";
    effects.toast({
      title: `${group.name} removed`,
      body: group.planIds.length ? `Its plans moved to ${receiver}.` : "",
      action: undoAction,
    });
  }

  function setPlanSetup(planId: string, setup: PlanSetup): void {
    const source = store.library.plans[planId];
    if (!source) return;
    const mapChanged = setup.mapId !== undefined && setup.mapId !== source.mapId;
    updatePlan(planId, {
      mapId: setup.mapId ?? source.mapId,
      modeId: setup.modeId ?? source.modeId,
      team: setup.team ?? source.team,
    });
    if (mapChanged) effects.clearRulers();
  }

  return {
    setTool,
    setDraft,
    armShip,
    deleteSelection,
    duplicateSelection,
    copySelection,
    paste,
    selectAll,
    nudge,
    rotateSelection,
    mirrorSelection,
    sizeAllShips,
    patchShips,
    toggleRing,
    assignShip,
    rememberShip,
    setStyle,
    toggleLayer,
    addFleet,
    newPage,
    deletePage,
    clearPage,
    updatePage,
    movePage,
    gotoPage,
    showPage,
    createPlan,
    updatePlan,
    duplicatePlan,
    deletePlan,
    movePlan,
    createGroup,
    updateGroup,
    deleteGroup,
    setPlanSetup,
  };
}

export type ChartActions = ReturnType<typeof createChartActions>;

export const chartActions: ChartActions = createChartActions(chart);

export const {
  setTool,
  setDraft,
  armShip,
  deleteSelection,
  duplicateSelection,
  copySelection,
  paste,
  selectAll,
  nudge,
  rotateSelection,
  mirrorSelection,
  sizeAllShips,
  patchShips,
  toggleRing,
  assignShip,
  rememberShip,
  setStyle,
  toggleLayer,
  addFleet,
  newPage,
  deletePage,
  clearPage,
  updatePage,
  movePage,
  gotoPage,
  showPage,
  createPlan,
  updatePlan,
  duplicatePlan,
  deletePlan,
  movePlan,
  createGroup,
  updateGroup,
  deleteGroup,
  setPlanSetup,
} = chartActions;
