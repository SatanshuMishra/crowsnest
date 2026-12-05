import { save } from "@tauri-apps/plugin-dialog";
import { flushSync } from "svelte";
import { chartApi } from "./api";
import { board } from "./board.svelte";
import type { ChartMode } from "./catalog.svelte";
import { mapArt } from "./map-art";
import { chart } from "./store.svelte";
import type { ChartMap, MapLayer, Page } from "./types";

export const EXPORT_SIZE = 1600;
export const EXPORT_BOARD_PX = 800;
export const FOOTER_HEIGHT = 56;
export const MUTED_MAP_FILTER = "saturate(0.42) brightness(0.92)";
export const LEFT_OUT_LAYERS: readonly string[] = ["map", "onion", "selection", "draft", "laser", "snap"];
export const INK_LAYER = "ink";
export const NO_PAGE_MESSAGE = "Open a plan to make a picture of its page.";

const MAP_LAYERS: readonly MapLayer[] = ["water", "land"];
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
  const sources = await Promise.all(MAP_LAYERS.map((layer) => mapArt(mapId, layer)));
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
  const url = URL.createObjectURL(new Blob([markup], { type: "image/svg+xml" }));
  try {
    context.drawImage(await loadImage(url), 0, 0, size, size);
  } finally {
    URL.revokeObjectURL(url);
  }
  const baseline = size + 36;
  context.fillStyle = token("--text");
  context.font = `600 22px ${token("--font-display")}`;
  context.fillText(plan.name, 24, baseline);
  const caption = exportCaption(page, map, mode);
  context.fillStyle = token("--text-muted");
  context.font = `400 18px ${token("--font-ui")}`;
  context.fillText(caption, size - 24 - context.measureText(caption).width, baseline);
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
