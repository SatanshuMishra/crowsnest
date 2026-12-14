import {
  arrayOf,
  cloneElements,
  hasFields,
  isInkStroke,
  isPlanElement,
  isRecord,
  isString,
  knownElement,
  knownInkStroke,
  pinRoutes,
  type FieldGuards,
} from "./elements";
import { uid } from "./geometry";
import { chart, withPlanFirstInGroup, type ChartStore } from "./store.svelte";
import type { InkStroke, Library, Page, Plan, PlanElement, Team } from "./types";

export const SHARE_VERSION = 1;
export const SHARE_PREFIX = `CRN${SHARE_VERSION}.`;
export const MAX_CODE_LENGTH = 500_000;
export const MAX_PAYLOAD_BYTES = 4_000_000;
export const MAX_SHARED_PAGES = 64;
export const MAX_PAGE_ELEMENTS = 600;
export const MAX_PAGE_STROKES = 1500;
export const MAX_MARK_POINTS = 4000;
export const MAX_SHARED_PLANS = 24;

const BASE64_CHUNK = 0x8000;

export const SHARE_MESSAGES = {
  notCode: `This is not a Crowsnest plan code. Codes start with ${SHARE_PREFIX}`,
  newer: "This code comes from a newer Crowsnest. Update Crowsnest, then paste it again.",
  tooLarge: "This code is too large to be a plan. Ask the sender for a smaller plan.",
  damaged: "The code is incomplete or damaged. Copy it again from the sender.",
  noPlan: "The code does not hold a plan.",
  missingPlan: "That plan no longer exists.",
  tooMany: `Paste at most ${MAX_SHARED_PLANS} codes at a time.`,
} as const;

export class ShareCodeError extends Error {
  override name = "ShareCodeError";
}

export interface SharedPlan {
  name: string;
  mapId: string;
  modeId: string;
  team: Team;
}

export interface SharedPage {
  name: string;
  clock: string;
  notes?: string;
  elements: PlanElement[];
  ink: InkStroke[];
}

export interface SharePayload {
  v: typeof SHARE_VERSION;
  plan: SharedPlan;
  pages: SharedPage[];
}

export interface ShareOptions {
  ink?: boolean;
}

const isTeam = (value: unknown): value is Team => value === 0 || value === 1;
const isOptionalString = (value: unknown): value is string | undefined => value === undefined || isString(value);

const PLAN_FIELDS: FieldGuards<SharedPlan> = { name: isString, mapId: isString, modeId: isString, team: isTeam };

const PAGE_FIELDS: FieldGuards<SharedPage> = {
  name: isString,
  clock: isString,
  notes: isOptionalString,
  elements: arrayOf(isPlanElement),
  ink: arrayOf(isInkStroke),
};

const isSharedPlan = (value: unknown): value is SharedPlan => isRecord(value) && hasFields(value, PLAN_FIELDS);
const isSharedPage = (value: unknown): value is SharedPage => isRecord(value) && hasFields(value, PAGE_FIELDS);

export function parseSharePayload(value: unknown): SharePayload | null {
  if (!isRecord(value) || value.v !== SHARE_VERSION || !isSharedPlan(value.plan)) return null;
  const pages = value.pages;
  if (!arrayOf(isSharedPage)(pages) || pages.length === 0 || pages.length > MAX_SHARED_PAGES) return null;
  return { v: SHARE_VERSION, plan: value.plan, pages };
}

function sharedPage(page: Page, ink: boolean): SharedPage {
  const base: SharedPage = { name: page.name, clock: page.clock, elements: page.elements, ink: ink ? page.ink : [] };
  return page.notes === undefined ? base : { ...base, notes: page.notes };
}

export function payloadOf(library: Library, planId: string, options: ShareOptions = {}): SharePayload | null {
  const plan = library.plans[planId];
  if (!plan) return null;
  const pages = plan.pageIds.flatMap((id) => {
    const page = library.pages[id];
    return page ? [sharedPage(page, options.ink ?? true)] : [];
  });
  return {
    v: SHARE_VERSION,
    plan: { name: plan.name, mapId: plan.mapId, modeId: plan.modeId, team: plan.team },
    pages,
  };
}

const roundNumbers = (_key: string, value: unknown): unknown =>
  typeof value === "number" ? Math.round(value * 1000) / 1000 : value;

export async function shareCode(library: Library, planId: string, options: ShareOptions = {}): Promise<string> {
  const payload = payloadOf(library, planId, options);
  if (!payload) throw new ShareCodeError(SHARE_MESSAGES.missingPlan);
  return SHARE_PREFIX + toBase64Url(await deflate(JSON.stringify(payload, roundNumbers)));
}

export async function readShareCode(code: string): Promise<SharePayload> {
  const text = Array.from(code)
    .filter((character) => character.trim() !== "")
    .join("");
  if (text.length > MAX_CODE_LENGTH) throw new ShareCodeError(SHARE_MESSAGES.tooLarge);
  if (!text.startsWith(SHARE_PREFIX)) {
    throw new ShareCodeError(/^CRN[0-9]+[.]/.test(text) ? SHARE_MESSAGES.newer : SHARE_MESSAGES.notCode);
  }
  const body = text.slice(SHARE_PREFIX.length);
  if (!/^[A-Za-z0-9_-]+$/.test(body)) throw new ShareCodeError(SHARE_MESSAGES.damaged);
  const payload = parseSharePayload(await decode(body));
  if (!payload) throw new ShareCodeError(SHARE_MESSAGES.noPlan);
  if (!payload.pages.every(withinPageLimits)) throw new ShareCodeError(SHARE_MESSAGES.tooLarge);
  return payload;
}

export async function shareCodes(library: Library, planIds: readonly string[], options: ShareOptions = {}): Promise<string> {
  if (planIds.length > MAX_SHARED_PLANS) throw new ShareCodeError(SHARE_MESSAGES.tooMany);
  const codes = await Promise.all(planIds.map((planId) => shareCode(library, planId, options)));
  return codes.join("\n");
}

const CODE_START = /CRN[0-9]+[.]/g;

export async function readShareCodes(text: string): Promise<SharePayload[]> {
  const compact = Array.from(text)
    .filter((character) => character.trim() !== "")
    .join("");
  const starts = Array.from(compact.matchAll(CODE_START), (match) => match.index);
  if (starts.length > MAX_SHARED_PLANS) throw new ShareCodeError(SHARE_MESSAGES.tooMany);
  const leading = starts[0] ?? 0;
  const codes =
    starts.length > 1 && leading === 0
      ? starts.map((start, index) => compact.slice(start, starts[index + 1]))
      : [compact];
  return Promise.all(codes.map(readShareCode));
}

const pointCount = (mark: PlanElement | InkStroke): number => ("points" in mark ? mark.points.length : 0);

export function withinPageLimits(page: SharedPage): boolean {
  return (
    page.elements.length <= MAX_PAGE_ELEMENTS &&
    page.ink.length <= MAX_PAGE_STROKES &&
    [...page.elements, ...page.ink].every((mark) => pointCount(mark) <= MAX_MARK_POINTS)
  );
}

async function decode(body: string): Promise<unknown> {
  try {
    return JSON.parse(await inflate(fromBase64Url(body)));
  } catch (error) {
    throw error instanceof ShareCodeError ? error : new ShareCodeError(SHARE_MESSAGES.damaged);
  }
}

export function importPayload(payload: SharePayload, groupId: string | null = null, store: ChartStore = chart): string {
  const catalog = store.catalog;
  const map = catalog.mapById(payload.plan.mapId);
  const mode = catalog.modeOf(map, payload.plan.modeId);
  const pages = payload.pages.map((entry): Page => {
    const page: Page = {
      id: uid("p"),
      name: entry.name || "Page",
      clock: entry.clock,
      elements: pinRoutes(cloneElements(entry.elements.map(knownElement))),
      ink: entry.ink.map((stroke) => ({ ...knownInkStroke(stroke), id: uid("i") })),
    };
    return entry.notes === undefined ? page : { ...page, notes: entry.notes };
  });
  const plan: Plan = {
    id: uid("plan"),
    name: payload.plan.name || "Imported plan",
    mapId: map ? map.id : payload.plan.mapId,
    modeId: map ? mode.id : payload.plan.modeId,
    team: payload.plan.team,
    pageIds: pages.map((page) => page.id),
    updatedAt: Date.now(),
  };
  store.change((library) =>
    withPlanFirstInGroup(
      {
        ...library,
        pages: { ...library.pages, ...Object.fromEntries(pages.map((page) => [page.id, page])) },
        plans: { ...library.plans, [plan.id]: plan },
      },
      plan.id,
      groupId,
    ),
  );
  store.openPlan(plan.id);
  return plan.id;
}

function toBase64Url(bytes: Uint8Array): string {
  const chunks = Array.from({ length: Math.ceil(bytes.length / BASE64_CHUNK) }, (_, index) =>
    String.fromCharCode(...bytes.subarray(index * BASE64_CHUNK, (index + 1) * BASE64_CHUNK)),
  );
  return btoa(chunks.join("")).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

function fromBase64Url(text: string): Uint8Array<ArrayBuffer> {
  const binary = atob(text.replaceAll("-", "+").replaceAll("_", "/"));
  return Uint8Array.from(binary, (character) => character.charCodeAt(0));
}

async function deflate(text: string): Promise<Uint8Array> {
  const stream = new Blob([text]).stream().pipeThrough(new CompressionStream("deflate-raw"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

async function inflate(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
  const reader = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw")).getReader();
  const decoder = new TextDecoder();
  const parts: string[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.byteLength;
    if (total > MAX_PAYLOAD_BYTES) {
      await reader.cancel();
      throw new ShareCodeError(SHARE_MESSAGES.tooLarge);
    }
    parts.push(decoder.decode(value, { stream: true }));
  }
  return parts.join("") + decoder.decode();
}
