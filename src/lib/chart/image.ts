import { save } from "@tauri-apps/plugin-dialog";
import { flushSync } from "svelte";
import { chartApi } from "./api";
import { board, boardHold } from "./board.svelte";
import type { ChartMode } from "./catalog.svelte";
import { MAP_LAYERS, mapImage } from "./map-art";
import { chart } from "./store.svelte";
import type { ChartMap, Library, Page, Point } from "./types";
import { storedZip, storedZipSize, uniqueNames } from "./zip";

export const EXPORT_SIZE = 1600;
export const EXPORT_BOARD_PX = 800;
export const FOOTER_HEIGHT = 56;
export const MUTED_MAP_FILTER = "saturate(0.42) brightness(0.92)";
export const LEFT_OUT_LAYERS: readonly string[] = ["map", "onion", "selection", "draft", "laser"];
export const INK_LAYER = "ink";
export const NO_PAGE_MESSAGE = "Open a plan to make a picture of its page.";
export const SHEET_TILE = 800;
export const SHEET_GAP = 16;
export const MAX_SHEET_PAGES = 36;
export const TOO_MANY_PAGES_MESSAGE = `One picture holds at most ${MAX_SHEET_PAGES} pages. Save a ZIP instead, or pick fewer plans.`;
export const NO_PLANS_MESSAGE = "Those plans no longer exist.";
export const MAX_ZIP_BYTES = 200 * 1024 * 1024;
export const ZIP_TOO_LARGE_MESSAGE = "These pictures add up to more than 200 MB, too much for one ZIP. Pick fewer plans.";
export const FOOTER_INSET = 24;
export const CAPTION_SHARE = 0.6;
export const ELLIPSIS = "…";

const BASE64_CHUNK = 0x8000;
const FILE_NAME_FORBIDDEN = new Set(["/", ":", "*", "?", '"', "<", ">", "|", String.fromCharCode(92)]);

const PAINT_PROPERTIES: readonly string[] = [
  "color",
  "display",
  "visibility",
  "opacity",
  "fill",
  "fill-opacity",
  "fill-rule",
  "stroke",
  "stroke-width",
  "stroke-opacity",
  "stroke-dasharray",
  "stroke-dashoffset",
  "stroke-linecap",
  "stroke-linejoin",
  "stroke-miterlimit",
  "paint-order",
  "vector-effect",
  "filter",
  "mix-blend-mode",
  "font-family",
  "font-size",
  "font-style",
  "font-weight",
  "letter-spacing",
  "text-anchor",
  "dominant-baseline",
];

export interface ImageOptions {
  includeInk?: boolean;
  size?: number;
}

export function imageFileName(planName: string, pageName: string): string {
  return Array.from(`${planName} - ${pageName}.png`)
    .filter((character) => !FILE_NAME_FORBIDDEN.has(character) && character >= " ")
    .join("");
}

export function exportCaption(page: Pick<Page, "name" | "clock">, map: Pick<ChartMap, "name">, mode: Pick<ChartMode, "label">): string {
  return [page.name, page.clock, map.name, mode.label].join(" · ");
}

export function fitText(text: string, maxWidth: number, measure: (value: string) => number): string {
  if (measure(text) <= maxWidth) return text;
  const characters = Array.from(text);
  const shortened = (count: number): string => `${characters.slice(0, count).join("").trimEnd()}${ELLIPSIS}`;
  const longest = (low: number, high: number): number => {
    if (low >= high) return low;
    const middle = Math.ceil((low + high) / 2);
    return measure(shortened(middle)) <= maxWidth ? longest(middle, high) : longest(low, middle - 1);
  };
  const count = longest(0, characters.length - 1);
  return count > 0 || measure(ELLIPSIS) <= maxWidth ? shortened(count) : "";
}

export function base64FromBytes(bytes: Uint8Array): string {
  const chunks = Array.from({ length: Math.ceil(bytes.length / BASE64_CHUNK) }, (_, index) =>
    String.fromCharCode(...bytes.subarray(index * BASE64_CHUNK, (index + 1) * BASE64_CHUNK)),
  );
  return btoa(chunks.join(""));
}

export function leftOutSelector(includeInk: boolean): string {
  const layers = includeInk ? LEFT_OUT_LAYERS : [...LEFT_OUT_LAYERS, INK_LAYER];
  return layers.map((layer) => `[data-layer="${layer}"]`).join(", ");
}

function inlinePaint(source: Element, target: Element): void {
  const style = getComputedStyle(source);
  const declarations = PAINT_PROPERTIES.map((property) => [property, style.getPropertyValue(property)] as const)
    .filter(([, value]) => value !== "")
    .map(([property, value]) => `${property}:${value}`);
  target.setAttribute("style", declarations.join(";"));
}

function boardMarkup(svg: SVGSVGElement, boardPx: number, k: number, includeInk: boolean): string {
  const previous = board.view;
  board.view = { x: 0, y: 0, k };
  try {
    flushSync();
    const copy = svg.cloneNode(true);
    if (!(copy instanceof SVGSVGElement)) throw new Error(NO_PAGE_MESSAGE);
    const sources = [svg, ...svg.querySelectorAll("*")];
    const targets = [copy, ...copy.querySelectorAll("*")];
    sources.forEach((source, index) => {
      const target = targets[index];
      if (target) inlinePaint(source, target);
    });
    copy.querySelectorAll(leftOutSelector(includeInk)).forEach((node) => node.remove());
    copy.removeAttribute("class");
    copy.setAttribute("xmlns", "http://www.w3.org/2000/svg");
    copy.setAttribute("width", String(boardPx));
    copy.setAttribute("height", String(boardPx));
    copy.setAttribute("viewBox", `0 0 ${boardPx} ${boardPx}`);
    return new XMLSerializer().serializeToString(copy);
  } finally {
    board.view = previous;
    flushSync();
  }
}

function loadImage(source: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error("The picture could not be drawn."));
    image.src = source;
  });
}

async function mapLayers(mapId: string): Promise<HTMLImageElement[]> {
  const sources = await Promise.all(MAP_LAYERS.map((layer) => mapImage(mapId, layer)));
  const settled = await Promise.allSettled(sources.flatMap((source) => (source ? [loadImage(source)] : [])));
  return settled.flatMap((result) => (result.status === "fulfilled" ? [result.value] : []));
}

function canvasBlob(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((resolve, reject) => {
    canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error("The picture could not be made."))), "image/png");
  });
}

export async function renderPagePng(options: ImageOptions = {}): Promise<Blob> {
  const size = options.size ?? EXPORT_SIZE;
  const plan = chart.plan;
  const page = chart.page;
  const map = chart.currentMap;
  const svg = board.svg;
  if (!plan || !page || !map || !svg) throw new Error(NO_PAGE_MESSAGE);
  const mode = chart.currentMode;
  const muted = chart.ui.mapTone === "muted";
  const boardPx = Math.min(size, EXPORT_BOARD_PX);
  const markup = boardMarkup(svg, boardPx, boardPx / map.imageKm, options.includeInk ?? true);
  const art = await mapLayers(map.id);
  const canvas = document.createElement("canvas");
  canvas.width = size;
  canvas.height = size + FOOTER_HEIGHT;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("The picture could not be made.");
  const tokens = getComputedStyle(document.documentElement);
  const token = (name: string): string => tokens.getPropertyValue(name).trim();
  context.fillStyle = token("--board-bg") || "#0e0f10";
  context.fillRect(0, 0, size, size + FOOTER_HEIGHT);
  context.filter = muted ? MUTED_MAP_FILTER : "none";
  art.forEach((image) => context.drawImage(image, 0, 0, size, size));
  context.filter = "none";
  context.drawImage(await loadImage(`data:image/svg+xml;charset=utf-8,${encodeURIComponent(markup)}`), 0, 0, size, size);
  const baseline = size + 36;
  const measure = (value: string): number => context.measureText(value).width;
  context.font = `400 18px ${token("--font-ui")}`;
  const caption = fitText(exportCaption(page, map, mode), (size - 2 * FOOTER_INSET) * CAPTION_SHARE, measure);
  const captionWidth = measure(caption);
  context.fillStyle = token("--text-muted");
  context.fillText(caption, size - FOOTER_INSET - captionWidth, baseline);
  context.font = `600 22px ${token("--font-display")}`;
  context.fillStyle = token("--text");
  context.fillText(fitText(plan.name, size - 3 * FOOTER_INSET - captionWidth, measure), FOOTER_INSET, baseline);
  return canvasBlob(canvas);
}

export async function copyPageImage(options: ImageOptions = {}): Promise<void> {
  const png = renderPagePng(options);
  await navigator.clipboard.write([new ClipboardItem({ "image/png": png })]);
}

export async function savePageImage(options: ImageOptions = {}): Promise<boolean> {
  const plan = chart.plan;
  const page = chart.page;
  if (!plan || !page) throw new Error(NO_PAGE_MESSAGE);
  const path = await save({
    title: "Save PNG",
    defaultPath: imageFileName(plan.name, page.name),
    filters: [{ name: "PNG image", extensions: ["png"] }],
  });
  if (!path) return false;
  const png = await renderPagePng(options);
  await chartApi.saveImage(path, base64FromBytes(new Uint8Array(await png.arrayBuffer())));
  return true;
}

export interface PlanPage {
  planId: string;
  pageId: string;
  fileName: string;
}

export function planPages(library: Library, planIds: readonly string[]): PlanPage[] {
  const pages = planIds.flatMap((planId) => {
    const plan = library.plans[planId];
    if (!plan) return [];
    return plan.pageIds.flatMap((pageId, index) => {
      const page = library.pages[pageId];
      return page ? [{ planId, pageId, fileName: imageFileName(plan.name, `${index + 1} ${page.name}`) }] : [];
    });
  });
  const names = uniqueNames(pages.map((page) => page.fileName));
  return pages.map((page, index) => ({ ...page, fileName: names[index] ?? page.fileName }));
}

export interface SheetLayout {
  width: number;
  height: number;
  spots: Point[];
}

export function sheetLayout(count: number, tile: number = SHEET_TILE, gap: number = SHEET_GAP): SheetLayout {
  const columns = Math.max(1, Math.ceil(Math.sqrt(count)));
  const rows = Math.max(1, Math.ceil(count / columns));
  const tileHeight = tile + FOOTER_HEIGHT;
  return {
    width: columns * tile + (columns + 1) * gap,
    height: rows * tileHeight + (rows + 1) * gap,
    spots: Array.from({ length: count }, (_, index): Point => [
      gap + (index % columns) * (tile + gap),
      gap + Math.floor(index / columns) * (tileHeight + gap),
    ]),
  };
}

export function zipFileName(planCount: number): string {
  return `Crowsnest - ${planCount} ${planCount === 1 ? "plan" : "plans"}.zip`;
}

function showPage(page: PlanPage): void {
  chart.openPlan(page.planId, page.pageId);
  flushSync();
}

function renderEachPage(
  pages: readonly PlanPage[],
  options: ImageOptions,
  check: (rendered: readonly Blob[]) => void = () => undefined,
): Promise<Blob[]> {
  return boardHold.during(() =>
    pages.reduce<Promise<Blob[]>>(async (previous, page) => {
      const rendered = await previous;
      showPage(page);
      const next = [...rendered, await renderPagePng(options)];
      check(next);
      return next;
    }, Promise.resolve([])),
  );
}

function namedPngs(pages: readonly PlanPage[], pngs: readonly Blob[]): { name: string; png: Blob }[] {
  return pngs.map((png, index) => ({ name: pages[index]?.fileName ?? `${index + 1}.png`, png }));
}

function pagesOf(planIds: readonly string[]): PlanPage[] {
  const pages = planPages(chart.library, planIds);
  if (!pages.length) throw new Error(NO_PLANS_MESSAGE);
  return pages;
}

async function renderSheet(pages: readonly PlanPage[], options: ImageOptions): Promise<Blob> {
  const tiles = await renderEachPage(pages, { ...options, size: SHEET_TILE });
  const layout = sheetLayout(tiles.length);
  const canvas = document.createElement("canvas");
  canvas.width = layout.width;
  canvas.height = layout.height;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("The picture could not be made.");
  context.fillStyle = getComputedStyle(document.documentElement).getPropertyValue("--board-bg").trim() || "#0e0f10";
  context.fillRect(0, 0, layout.width, layout.height);
  const bitmaps = await Promise.all(tiles.map((tile) => createImageBitmap(tile)));
  bitmaps.forEach((bitmap, index) => {
    const [x, y] = layout.spots[index] ?? [0, 0];
    context.drawImage(bitmap, x, y);
    bitmap.close();
  });
  return canvasBlob(canvas);
}

export async function copyPlansImage(planIds: readonly string[], options: ImageOptions = {}): Promise<number> {
  const pages = pagesOf(planIds);
  if (pages.length > MAX_SHEET_PAGES) throw new Error(TOO_MANY_PAGES_MESSAGE);
  await navigator.clipboard.write([new ClipboardItem({ "image/png": renderSheet(pages, options) })]);
  return pages.length;
}

export async function savePlansZip(planIds: readonly string[], options: ImageOptions = {}): Promise<number | null> {
  const pages = pagesOf(planIds);
  const path = await save({
    title: "Save pictures",
    defaultPath: zipFileName(planIds.length),
    filters: [{ name: "ZIP archive", extensions: ["zip"] }],
  });
  if (!path) return null;
  const pngs = await renderEachPage(pages, options, (rendered) => {
    const size = storedZipSize(namedPngs(pages, rendered).map(({ name, png }) => ({ name, size: png.size })));
    if (size > MAX_ZIP_BYTES) throw new Error(ZIP_TOO_LARGE_MESSAGE);
  });
  const entries = await Promise.all(
    namedPngs(pages, pngs).map(async ({ name, png }) => ({ name, bytes: new Uint8Array(await png.arrayBuffer()) })),
  );
  await chartApi.saveZip(path, base64FromBytes(storedZip(entries)));
  return pages.length;
}
