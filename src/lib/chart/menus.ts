import { chartActions, type ChartActions } from "./actions";
import { fit, startRouteFrom } from "./board.svelte";
import { RANGE_KINDS, roman, type ChartCatalogStore, type RangeKind } from "./catalog.svelte";
import { uid } from "./geometry";
import { CLASSES } from "./hulls";
import { overlays } from "./overlays.svelte";
import { chart, type ChartStore, type ChartTool, type LayerName } from "./store.svelte";
import type {
  ChartShip,
  ColorKey,
  DashKey,
  HeadKey,
  MarkerIcon,
  PlanElement,
  Point,
  RangeKindId,
  ShipClass,
  ShipElement,
  ShipState,
  Side,
  TextSize,
} from "./types";
import type { ChartIconName, LabelRequest, RadialItem, RadialRequest, ShipPickerRequest } from "./ui-types";

export interface MenuContext {
  id: string | null;
  world: Point;
  clientX: number;
  clientY: number;
}

export interface BoardMenuRequest extends MenuContext {
  pointerId: number | null;
  dragging: boolean;
}

export interface ChartMenu {
  title: string;
  items: RadialItem[];
}

export interface MenuBoard {
  fit: (animate?: boolean) => void;
  startRouteFrom: (shipId: string) => void;
}

export interface MenuOverlays {
  openRadial: (request: RadialRequest) => void;
  openShipPicker: (request: ShipPickerRequest) => void;
  editLabel: (request: LabelRequest) => void;
}

export interface MenuDeps {
  store: ChartStore;
  actions: ChartActions;
  board: MenuBoard;
  overlays: MenuOverlays;
}

export interface MarkerChoice {
  id: MarkerIcon;
  label: string;
}

export const MARKER_CHOICES: readonly MarkerChoice[] = [
  { id: "smoke", label: "Smoke" },
  { id: "target", label: "Focus" },
  { id: "attention", label: "Danger" },
  { id: "flag", label: "Rally" },
  { id: "plane", label: "Aircraft" },
  { id: "eye", label: "Spotting" },
];

export const SWATCH_KEYS: readonly ColorKey[] = ["ink", "ally", "enemy", "amber", "violet", "blue", "laser"];

export const COLOR_NAMES: Readonly<Record<ColorKey, string>> = {
  ink: "Ink",
  ally: "Friendly",
  enemy: "Enemy",
  amber: "Amber",
  violet: "Violet",
  blue: "Blue",
  laser: "Signal",
};

export const colorVar = (key: ColorKey): string => (key === "laser" ? "var(--laser)" : `var(--plan-${key})`);

export const COMPASS_POINTS: readonly (readonly [string, number])[] = [
  ["N", 0],
  ["NE", 45],
  ["E", 90],
  ["SE", 135],
  ["S", 180],
  ["SW", 225],
  ["W", 270],
  ["NW", 315],
];

const DASHES: readonly (readonly [DashKey, string])[] = [
  ["solid", "Solid"],
  ["dashed", "Dashed"],
  ["dotted", "Dotted"],
];

const WIDTHS: readonly (readonly [number, string])[] = [
  [1.5, "Thin"],
  [2.5, "Regular"],
  [4, "Bold"],
];

const HEADS: readonly (readonly [HeadKey, string])[] = [
  ["none", "No head"],
  ["end", "Arrow"],
  ["both", "Both ends"],
];

const SIZES: readonly (readonly [TextSize, string])[] = [
  ["sm", "Small"],
  ["md", "Medium"],
  ["lg", "Large"],
];

const DRAWING_TITLES: Readonly<Record<Exclude<PlanElement["kind"], "ship">, string>> = {
  arrow: "Arrow",
  route: "Route",
  circle: "Circle",
  area: "Area",
  text: "Note",
  marker: "Marker",
};

const RANGE_ICONS: Partial<Record<RangeKindId, ChartIconName>> = {
  torp: "arrow",
  air: "plane",
  main: "target",
  airstrike: "plane",
};

export const sideWord = (side: Side): string => (side === "ally" ? "Friendly" : "Enemy");

export const otherSide = (side: Side): Side => (side === "ally" ? "enemy" : "ally");

export function className(cls: ShipClass): string {
  return CLASSES.find((entry) => entry.id === cls)?.name ?? "Ship";
}

export function shortRangeLabel(kind: RangeKind): string {
  return kind.label
    .replace("Main battery", "Guns")
    .replace("Air detection", "Air detect")
    .replace("Sub surveillance", "Sub radar");
}

export function shortShipName(name: string): string {
  return name.length > 11 ? `${name.slice(0, 10)}…` : name;
}

export interface RecentSearch {
  recentIds: readonly string[];
  query: string;
  cls: ShipClass | null;
  recentLimit: number;
  minTier: number;
  limit: number;
}

export interface ShipList {
  recentCount: number;
  ships: ChartShip[];
}

export function shipsWithRecent(catalog: ChartCatalogStore, search: RecentSearch): ShipList {
  const recents = search.recentIds
    .map((id) => catalog.shipById(id))
    .filter((ship): ship is ChartShip => ship !== null && (!search.cls || ship.cls === search.cls))
    .slice(0, search.recentLimit);
  const found = catalog.searchShips(search.query, { cls: search.cls, minTier: search.minTier, limit: search.limit });
  const ships = [...new Map([...recents, ...found].map((ship) => [ship.id, ship])).values()];
  return { recentCount: recents.length, ships };
}

const isShip = (element: PlanElement): element is ShipElement => element.kind === "ship";

export function createMenus({ store, actions, board, overlays: bus }: MenuDeps) {
  const catalog = store.catalog;
  const tool = (label: string, icon: ChartIconName, name: ChartTool): RadialItem => ({
    label,
    icon,
    run: () => actions.setTool(name),
  });
  const toggle = (label: string, icon: ChartIconName, layer: LayerName): RadialItem => ({
    label,
    icon,
    keep: true,
    checked: store.ui.layers[layer],
    run: () => actions.toggleLayer(layer),
  });
  const shipsIn = (ids: readonly string[]): ShipElement[] =>
    store.elements.filter((element): element is ShipElement => isShip(element) && ids.includes(element.id));

  function pickShipAt(context: MenuContext, side: Side, cls: ShipClass | null, onPick: (shipId: string) => void): void {
    bus.openShipPicker({ at: [context.clientX, context.clientY], side, cls, onPick });
  }

  function classRing(context: MenuContext, side: Side): RadialItem[] {
    return [
      ...CLASSES.map((entry) => ({
        label: entry.id === "cv" ? "Carrier" : entry.name,
        glyph: { cls: entry.id, side },
        run: () => actions.armShip(side, entry.id),
      })),
      {
        label: "By name",
        icon: "search",
        run: () =>
          pickShipAt(context, side, null, (shipId) => {
            const ship = catalog.shipById(shipId);
            if (ship) actions.armShip(side, ship.cls, ship.id);
          }),
      },
      { label: "Full fleet", icon: "group", run: () => actions.addFleet(side) },
    ];
  }

  function pageRing(): RadialItem[] {
    return [
      { label: "Next phase", icon: "pages", run: () => actions.newPage("next") },
      { label: "Duplicate", icon: "copy", run: () => actions.newPage("copy") },
      { label: "With ink", icon: "ink", run: () => actions.newPage("copy-ink") },
      { label: "Blank", icon: "page", run: () => actions.newPage("blank") },
      { label: "Clear plan", icon: "eraser", run: () => actions.clearPage("plan") },
      { label: "Clear ink", icon: "ink", run: () => actions.clearPage("ink") },
      { label: "Clear all", icon: "trash", danger: true, run: () => actions.clearPage("all") },
      { label: "Delete", icon: "close", danger: true, run: () => actions.deletePage() },
    ];
  }

  function inkRing(): RadialItem[] {
    return [
      tool("Ink pen", "ink", "ink"),
      tool("Eraser", "eraser", "eraser"),
      tool("Laser", "laser", "laser"),
      toggle("Show ink", "eye", "ink"),
      { label: "Clear ink", icon: "trash", run: () => actions.clearPage("ink") },
    ];
  }

  function viewRing(): RadialItem[] {
    return [
      { label: "Fit map", icon: "target", run: () => board.fit() },
      toggle("Grid", "grid", "grid"),
      toggle("Caps", "caps", "caps"),
      toggle("Ranges", "rings", "ranges"),
      toggle("Labels", "label", "labels"),
      toggle("Enemies", "eyeOff", "enemies"),
      toggle("Onion skin", "onion", "onion"),
      { label: "Present", icon: "present", run: () => store.setUi({ present: true, selection: [] }) },
    ];
  }

  function rootMenu(context: MenuContext): RadialItem[] {
    const hasClipboard = (store.ui.clipboard?.length ?? 0) > 0;
    return [
      {
        label: "Add ship",
        icon: "addShip",
        children: [
          { label: "Friendly", glyph: { cls: "ca", side: "ally" }, children: classRing(context, "ally") },
          { label: "Enemy", glyph: { cls: "ca", side: "enemy" }, children: classRing(context, "enemy") },
        ],
      },
      {
        label: "Marker",
        icon: "flag",
        children: MARKER_CHOICES.map((marker) => ({
          label: marker.label,
          icon: marker.id,
          run: () =>
            store.addElements(
              [{ id: uid("m"), kind: "marker", at: context.world, icon: marker.id, color: store.ui.style.color }],
              { select: true },
            ),
        })),
      },
      {
        label: "Draw",
        icon: "arrow",
        children: [
          tool("Arrow", "arrow", "arrow"),
          tool("Curved", "route", "curve"),
          tool("Route", "speed", "route"),
          tool("Line", "line", "line"),
          tool("Circle", "circle", "circle"),
          tool("Area", "area", "area"),
          tool("Text", "text", "text"),
        ],
      },
      { label: "Page", icon: "page", children: pageRing() },
      {
        label: "Ink",
        icon: "ink",
        get children() {
          return inkRing();
        },
      },
      {
        label: "View",
        icon: "eye",
        get children() {
          return viewRing();
        },
      },
      tool("Ruler", "ruler", "ruler"),
      hasClipboard
        ? { label: "Paste here", icon: "copy", run: () => actions.paste(context.world) }
        : { label: "Select all", icon: "select", run: () => actions.selectAll() },
    ];
  }

  function presentMenu(): RadialItem[] {
    return [
      tool("Laser", "laser", "laser"),
      { label: "Next", icon: "chevron", run: () => actions.gotoPage(1) },
      tool("Ink pen", "ink", "ink"),
      { label: "Exit", icon: "close", run: () => store.setUi({ present: false }) },
      { label: "Clear ink", icon: "trash", run: () => actions.clearPage("ink") },
      tool("Eraser", "eraser", "eraser"),
      { label: "Previous", icon: "back", run: () => actions.gotoPage(-1) },
    ];
  }

  function shipChoices(context: MenuContext, element: ShipElement): RadialItem[] {
    const { ships } = shipsWithRecent(catalog, {
      recentIds: store.ui.recentShips,
      query: "",
      cls: element.cls,
      recentLimit: Number.POSITIVE_INFINITY,
      minTier: 10,
      limit: 12,
    });
    return [
      ...ships.slice(0, 7).map((ship) => ({
        label: shortShipName(ship.name),
        glyph: { cls: ship.cls, side: element.side },
        checked: element.shipId === ship.id,
        run: () => actions.assignShip(element.id, ship.id),
      })),
      {
        label: "Search",
        icon: "search",
        run: () => pickShipAt(context, element.side, element.cls, (shipId) => actions.assignShip(element.id, shipId)),
      },
    ];
  }

  function rangesRing(id: string): RadialItem[] {
    const element = store.elementById(id);
    if (!element || !isShip(element)) return [];
    const kinds = catalog.availableRanges(element).slice(0, element.rings.length ? 7 : 8);
    const items: RadialItem[] = kinds.map((kind) => ({
      label: shortRangeLabel(kind),
      icon: RANGE_ICONS[kind.id] ?? "rings",
      keep: true,
      checked: element.rings.includes(kind.id),
      run: () => actions.toggleRing([id], kind.id),
    }));
    return element.rings.length
      ? [...items, { label: "All off", icon: "eyeOff", keep: true, run: () => actions.patchShips([id], { rings: [] }) }]
      : items;
  }

  function headingRing(ids: readonly string[]): RadialItem[] {
    return COMPASS_POINTS.map(([label, heading]) => ({
      label,
      bearing: heading,
      run: () => actions.patchShips(ids, { heading }),
    }));
  }

  function statusRing(ids: readonly string[]): RadialItem[] {
    const ships = shipsIn(ids);
    const all = (state: ShipState): boolean => ships.every((ship) => ship.state === state);
    return [
      { label: "Active", icon: "ship", checked: all("active"), run: () => actions.patchShips(ids, { state: "active" }) },
      {
        label: "Unspotted",
        icon: "unspotted",
        checked: all("unspotted"),
        run: () => actions.patchShips(ids, { state: "unspotted" }),
      },
    ];
  }

  function shipMenu(context: MenuContext, element: ShipElement): RadialItem[] {
    const ids = [element.id];
    const other = otherSide(element.side);
    return [
      { label: "Ship", icon: "search", children: shipChoices(context, element) },
      {
        label: "Ranges",
        icon: "rings",
        get children() {
          return rangesRing(element.id);
        },
      },
      { label: "Heading", icon: "compass", children: headingRing(ids) },
      { label: "Status", icon: "status", children: statusRing(ids) },
      { label: "Delete", icon: "trash", danger: true, run: () => actions.deleteSelection() },
      { label: "Route", icon: "speed", run: () => board.startRouteFrom(element.id) },
      {
        label: "Label",
        icon: "label",
        run: () => bus.editLabel({ elementId: element.id, at: [context.clientX, context.clientY] }),
      },
      {
        label: "Edit",
        icon: "more",
        children: [
          { label: "Duplicate", icon: "copy", run: () => actions.duplicateSelection() },
          { label: "Copy", icon: "page", run: () => actions.copySelection() },
          {
            label: `Make ${sideWord(other).toLowerCase()}`,
            glyph: { cls: element.cls, side: other },
            run: () => actions.patchShips(ids, { side: other }),
          },
          ...CLASSES.filter((entry) => entry.id !== element.cls).map((entry) => ({
            label: entry.short,
            glyph: { cls: entry.id, side: element.side },
            run: () => actions.patchShips(ids, { cls: entry.id, shipId: null }),
          })),
        ],
      },
    ];
  }

  function swatchRing(ids: readonly string[]): RadialItem[] {
    const drawings = store.elements.filter((element) => !isShip(element) && ids.includes(element.id));
    return SWATCH_KEYS.map((key) => ({
      label: COLOR_NAMES[key],
      swatch: colorVar(key),
      checked: drawings.every((element) => "color" in element && element.color === key),
      run: () => actions.setStyle({ color: key }),
    }));
  }

  function drawingMenu(element: Exclude<PlanElement, ShipElement>): RadialItem[] {
    const ids = store.ui.selection;
    const items: (RadialItem | null)[] = [
      { label: "Colour", icon: "palette", children: swatchRing(ids) },
      "dash" in element
        ? {
            label: "Style",
            icon: "dash",
            children: DASHES.map(([value, label]) => ({
              label,
              icon: value === "solid" ? "line" : "dash",
              checked: element.dash === value,
              run: () => actions.setStyle({ dash: value }),
            })),
          }
        : null,
      "width" in element
        ? {
            label: "Width",
            icon: "stroke",
            children: WIDTHS.map(([value, label]) => ({
              label,
              icon: "stroke",
              checked: element.width === value,
              run: () => actions.setStyle({ width: value }),
            })),
          }
        : null,
      element.kind === "text"
        ? {
            label: "Size",
            icon: "text",
            children: SIZES.map(([value, label]) => ({
              label,
              icon: "text",
              checked: element.size === value,
              run: () =>
                store.updateElements(ids, (target) => (target.kind === "text" ? { ...target, size: value } : target)),
            })),
          }
        : null,
      "head" in element
        ? {
            label: "Ends",
            icon: "arrow",
            children: HEADS.map(([value, label]) => ({
              label,
              icon: value === "none" ? "line" : "arrow",
              checked: element.head === value,
              run: () => actions.setStyle({ head: value }),
            })),
          }
        : null,
      { label: "Delete", icon: "trash", danger: true, run: () => actions.deleteSelection() },
      { label: "Duplicate", icon: "copy", run: () => actions.duplicateSelection() },
      element.kind === "arrow" && element.control
        ? {
            label: "Straighten",
            icon: "line",
            run: () =>
              store.updateElements([element.id], (target) =>
                target.kind === "arrow" ? { ...target, control: null } : target,
              ),
          }
        : null,
      element.kind === "marker"
        ? {
            label: "Marker",
            icon: element.icon,
            children: MARKER_CHOICES.map((marker) => ({
              label: marker.label,
              icon: marker.id,
              checked: element.icon === marker.id,
              run: () =>
                store.updateElements([element.id], (target) =>
                  target.kind === "marker" ? { ...target, icon: marker.id } : target,
                ),
            })),
          }
        : null,
      { label: "Copy", icon: "page", run: () => actions.copySelection() },
    ];
    return items.filter((item): item is RadialItem => item !== null).slice(0, 8);
  }

  function hasRange(ship: ShipElement, kind: RangeKindId): boolean {
    return catalog.rangeValue({ shipId: ship.shipId, cls: ship.cls, build: "stock" }, kind) !== null;
  }

  function fleetRangesRing(ids: readonly string[]): RadialItem[] {
    const ships = shipsIn(ids);
    return RANGE_KINDS.slice(0, 6).map((kind) => ({
      label: shortRangeLabel(kind),
      icon: "rings",
      keep: true,
      checked: ships.every((ship) => ship.rings.includes(kind.id) || !hasRange(ship, kind.id)),
      run: () =>
        actions.toggleRing(
          shipsIn(ids)
            .filter((ship) => hasRange(ship, kind.id))
            .map((ship) => ship.id),
          kind.id,
        ),
    }));
  }

  const TURNS: readonly (readonly [string, number])[] = [
    ["Right 15°", 15],
    ["Right 45°", 45],
    ["Right 90°", 90],
    ["Half turn", 180],
    ["Left 90°", -90],
    ["Left 45°", -45],
    ["Left 15°", -15],
  ];

  function turnRing(): RadialItem[] {
    return TURNS.map(([label, degrees]) => ({
      label,
      bearing: degrees,
      keep: true,
      run: () => actions.rotateSelection(degrees),
    }));
  }

  function editRing(): RadialItem[] {
    return [
      { label: "Duplicate", icon: "copy", run: () => actions.duplicateSelection() },
      { label: "Flip vertically", icon: "mirror", run: () => actions.flipSelection("topBottom") },
      { label: "Flip horizontally", icon: "mirror", run: () => actions.flipSelection("leftRight") },
      { label: "Copy", icon: "page", run: () => actions.copySelection() },
    ];
  }

  function multiMenu(list: readonly PlanElement[]): RadialItem[] {
    const ships = list.filter(isShip).map((element) => element.id);
    const drawings = list.filter((element) => !isShip(element)).map((element) => element.id);
    const items: (RadialItem | null)[] = [
      ships.length
        ? {
            label: "Ranges",
            icon: "rings",
            get children() {
              return fleetRangesRing(ships);
            },
          }
        : null,
      ships.length ? { label: "Heading", icon: "compass", children: headingRing(ships) } : null,
      ships.length ? { label: "Status", icon: "status", children: statusRing(ships) } : null,
      drawings.length ? { label: "Colour", icon: "palette", children: swatchRing(drawings) } : null,
      { label: "Delete", icon: "trash", danger: true, run: () => actions.deleteSelection() },
      ships.length ? { label: "Turn", icon: "turn", children: turnRing() } : null,
      { label: "Edit", icon: "more", children: editRing() },
      { label: "Deselect", icon: "close", run: () => store.setUi({ selection: [] }) },
    ];
    return items.filter((item): item is RadialItem => item !== null);
  }

  function shipTitle(element: ShipElement): string {
    const ship = catalog.shipById(element.shipId);
    return ship ? `${roman(ship.tier)} ${ship.name}` : `${sideWord(element.side)} ${className(element.cls).toLowerCase()}`;
  }

  function menuFor(context: MenuContext): ChartMenu {
    if (store.ui.present) return { title: "Present", items: presentMenu() };
    if (!context.id) return { title: "", items: rootMenu(context) };
    const list = store.selected;
    if (list.length > 1) return { title: `${list.length} selected`, items: multiMenu(list) };
    const element = store.elementById(context.id);
    if (!element) return { title: "", items: rootMenu(context) };
    if (isShip(element)) return { title: shipTitle(element), items: shipMenu(context, element) };
    const title = element.kind === "arrow" && element.head === "none" ? "Line" : DRAWING_TITLES[element.kind];
    return { title, items: drawingMenu(element) };
  }

  function openBoardMenu(request: BoardMenuRequest): void {
    const id = request.id;
    if (id && !store.ui.selection.includes(id)) store.setUi({ selection: [id] });
    if (!id && store.ui.selection.length && !store.ui.present) store.setUi({ selection: [] });
    const menu = menuFor(request);
    bus.openRadial({
      x: request.clientX,
      y: request.clientY,
      title: menu.title,
      items: menu.items,
      pointerId: request.dragging ? request.pointerId : null,
      dragging: request.dragging,
    });
  }

  return { menuFor, openBoardMenu };
}

export type ChartMenus = ReturnType<typeof createMenus>;

export const chartMenus: ChartMenus = createMenus({
  store: chart,
  actions: chartActions,
  board: { fit, startRouteFrom },
  overlays,
});

export const { menuFor, openBoardMenu } = chartMenus;
