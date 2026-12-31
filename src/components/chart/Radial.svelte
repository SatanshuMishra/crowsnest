<script lang="ts">
  import { flushSync, tick, untrack } from "svelte";
  import { board } from "../../lib/chart/board.svelte";
  import { overlays } from "../../lib/chart/overlays.svelte";
  import {
    BEAD,
    BRANCH_DEPTH,
    DRAG_SLOP,
    HUB,
    ICON_R,
    INNER,
    MAX_ITEMS,
    OUTER,
    branchMarkPath,
    captionAbove,
    clampCentre,
    hoverAt,
    itemAngles,
    notchPath,
    polar,
    ringPositions,
    wedgePath,
    wedgeSpan,
    type RadialHover,
    type Viewport,
  } from "../../lib/chart/radial";
  import type { Point } from "../../lib/chart/types";
  import type { RadialItem, RadialRequest } from "../../lib/chart/ui-types";
  import { focusOnLeave } from "../../lib/modal";
  import ChartIcon from "./ChartIcon.svelte";
  import RadialVisual from "./RadialVisual.svelte";

  interface Ring {
    key: number;
    source: () => readonly RadialItem[];
    items: readonly RadialItem[];
    centre: Point;
    title: string;
    from: Point | null;
    chosen: number | null;
    leaving: boolean;
    leftAt: Point | null;
  }

  type Mode = "click" | "drag";

  const LEAVE_MS = 140;
  const SIZE = OUTER * 2;
  const LABEL_SIZE = 11;
  const KEY_SIZE = 9;
  const CRUMB = " › ";

  let layer = $state<HTMLDivElement>();
  let shown = $state.raw<readonly Ring[]>([]);
  let hovered = $state.raw<RadialHover | null>(null);
  let pressed = $state<number | null>(null);
  let open = $state(false);
  let label = $state("Board menu");
  let viewport = $state.raw<Viewport>({ width: innerWidth, height: innerHeight });

  let mode: Mode = "click";
  let origin: Point = [0, 0];
  let moved = false;
  let pressTarget: RadialHover | null = null;
  let captured: number | null = null;
  let current: RadialRequest | null = null;
  let returnFocus: Element | null = null;
  let nextKey = 1;

  const stack = $derived(shown.filter((ring) => !ring.leaving));
  const top = $derived(stack.at(-1));
  const uid = $props.id();
  const wedgeId = (ring: Ring, index: number): string => `${uid}-${ring.key}-${index}`;
  const activeId = $derived(top && hovered?.kind === "item" ? wedgeId(top, hovered.index) : undefined);
  const positions = $derived(ringPositions(stack, viewport));
  const above = $derived(captionAbove(positions, viewport));
  const trail = $derived(positions.slice(1).map((point, index): [Point, Point] => [positions[index] ?? point, point]));
  const announcement = $derived(
    hovered?.kind === "hub" ? (stack.length > 1 ? "Back" : "Close") : hovered ? (top?.items[hovered.index]?.label ?? "") : "",
  );

  const resolve = (source: () => readonly RadialItem[]): readonly RadialItem[] => source().slice(0, MAX_ITEMS);

  function makeRing(source: () => readonly RadialItem[], centre: Point, title: string, from: Point | null): Ring {
    const key = nextKey;
    nextKey += 1;
    return {
      key,
      source,
      items: resolve(source),
      centre: clampCentre(centre, viewport),
      title,
      from,
      chosen: null,
      leaving: false,
      leftAt: null,
    };
  }

  const swap = (from: Ring, to: Ring): readonly Ring[] => shown.map((ring) => (ring.key === from.key ? to : ring));

  function placeOf(ring: Ring): Point {
    if (ring.leftAt) return ring.leftAt;
    return positions[stack.indexOf(ring)] ?? ring.centre;
  }

  function crumbsOf(ring: Ring): string {
    const depth = stack.indexOf(ring);
    return stack
      .slice(0, depth + 1)
      .map((entry) => entry.title)
      .filter((title) => title !== "")
      .join(CRUMB);
  }

  function firstEnabled(items: readonly RadialItem[]): RadialHover | null {
    const index = items.findIndex((item) => !item.disabled);
    const angle = itemAngles(items.length)[index];
    return index < 0 || angle === undefined ? null : { kind: "item", index, distance: ICON_R, angle };
  }

  function hoverFrom(point: Point): RadialHover | null {
    return top ? hoverAt(top.centre, top.items.length, point) : null;
  }

  function release(): void {
    if (captured !== null && layer?.hasPointerCapture(captured)) layer.releasePointerCapture(captured);
    captured = null;
  }

  function start(request: RadialRequest): void {
    release();
    current = request;
    if (!open) returnFocus = document.activeElement;
    viewport = { width: innerWidth, height: innerHeight };
    const root = makeRing(() => request.items, [request.x, request.y], request.title, null);
    shown = [root];
    label = request.title || "Board menu";
    open = true;
    mode = request.dragging ? "drag" : "click";
    origin = [request.x, request.y];
    moved = false;
    pressed = null;
    pressTarget = null;
    hovered = request.pointerId === null && !request.dragging ? firstEnabled(root.items) : null;
    void tick().then(() => {
      if (current !== request || !layer) return;
      requestAnimationFrame(() => {
        if (current === request) layer?.focus({ preventScroll: true });
      });
      if (request.pointerId === null) return;
      try {
        layer.setPointerCapture(request.pointerId);
        captured = request.pointerId;
      } catch {
        mode = "click";
      }
    });
  }

  function finish(): void {
    current = null;
    if (!open) return;
    release();
    open = false;
    shown = [];
    hovered = null;
    pressed = null;
    pressTarget = null;
    mode = "click";
    const target = returnFocus;
    returnFocus = null;
    focusOnLeave(target)();
  }

  function close(): void {
    if (!open) return;
    finish();
    overlays.closeRadial();
  }

  $effect(() => {
    const request = overlays.radial;
    untrack(() => {
      if (request === current) return;
      if (request) start(request);
      else finish();
    });
  });

  function activate(index: number, viaDrag = false): void {
    const ring = top;
    const item = ring?.items[index];
    if (!ring || !item || item.disabled) return;
    if (item.children) {
      const [ix, iy] = polar(ICON_R, itemAngles(ring.items.length)[index] ?? 0);
      const from: Point = [ring.centre[0] + ix, ring.centre[1] + iy];
      const child = makeRing(() => item.children ?? [], from, item.label, from);
      shown = [...swap(ring, { ...ring, chosen: index }), child];
      hovered = null;
      if (!viaDrag) mode = "click";
      return;
    }
    if (item.keep) {
      item.run?.();
      shown = swap(ring, { ...ring, items: resolve(ring.source) });
      return;
    }
    close();
    item.run?.();
  }

  function back(): void {
    const ring = top;
    const parent = stack.at(-2);
    if (!ring || !parent) {
      close();
      return;
    }
    const leftAt = placeOf(ring);
    const restored: Ring = { ...parent, chosen: null, items: resolve(parent.source) };
    shown = shown.map((entry) =>
      entry.key === ring.key ? { ...entry, leaving: true, leftAt } : entry.key === parent.key ? restored : entry,
    );
    hovered = null;
    setTimeout(() => {
      shown = shown.filter((entry) => entry.key !== ring.key);
    }, LEAVE_MS);
  }

  function backTo(depth: number): void {
    while (open && stack.length - 1 > depth) back();
  }

  const pointOf = (event: PointerEvent): Point => [event.clientX, event.clientY];

  function onpointermove(event: PointerEvent): void {
    if (!open) return;
    const point = pointOf(event);
    if (mode === "drag" && Math.hypot(point[0] - origin[0], point[1] - origin[1]) > DRAG_SLOP) moved = true;
    hovered = hoverFrom(point);
    if (mode === "drag" && moved && hovered?.kind === "item" && hovered.distance > BRANCH_DEPTH) {
      const item = top?.items[hovered.index];
      if (item?.children && !item.disabled) {
        activate(hovered.index, true);
        hovered = hoverFrom(point);
      }
    }
  }

  function reopen(event: PointerEvent): void {
    const [x, y] = pointOf(event);
    close();
    flushSync();
    const target = document.elementFromPoint(x, y);
    if (!target || !board.svg?.contains(target)) return;
    target.dispatchEvent(
      new PointerEvent("pointerdown", {
        bubbles: true,
        cancelable: true,
        composed: true,
        clientX: x,
        clientY: y,
        button: 2,
        buttons: 2,
        pointerId: event.pointerId,
        pointerType: event.pointerType,
        isPrimary: event.isPrimary,
      }),
    );
  }

  function onpointerdown(event: PointerEvent): void {
    if (!open) return;
    event.preventDefault();
    if (event.button === 2) {
      reopen(event);
      return;
    }
    if (event.button !== 0) return;
    const bead = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-bead]") : null;
    if (bead) {
      backTo(Number(bead.dataset.bead));
      return;
    }
    const hit = hoverFrom(pointOf(event));
    if (!hit) {
      close();
      return;
    }
    pressed = hit.kind === "item" ? hit.index : null;
    hovered = hit;
    pressTarget = hit;
  }

  function onpointerup(event: PointerEvent): void {
    if (!open) return;
    const hit = hoverFrom(pointOf(event));
    if (mode === "drag") {
      mode = "click";
      if (!moved || !hit || hit.kind === "hub") return;
      if (!top?.items[hit.index]?.children) activate(hit.index);
      return;
    }
    if (event.button !== 0) return;
    const started = pressTarget;
    pressTarget = null;
    pressed = null;
    if (!started || !hit) return;
    if (started.kind === "hub" && hit.kind === "hub") back();
    else if (started.kind === "item" && hit.kind === "item" && hit.index === started.index) activate(hit.index);
  }

  function step(delta: number): void {
    const items = top?.items ?? [];
    const count = items.length;
    if (count === 0) return;
    let next = hovered?.kind === "item" ? hovered.index : -1;
    for (let tries = 0; tries < count; tries += 1) {
      next = (next + delta + count) % count;
      if (!items[next]?.disabled) break;
    }
    hovered = { kind: "item", index: next, distance: ICON_R, angle: itemAngles(count)[next] ?? 0 };
  }

  function activateFromKeys(index: number): void {
    const depth = stack.length;
    activate(index);
    if (open && top && stack.length > depth) hovered = firstEnabled(top.items);
  }

  function onkey(event: KeyboardEvent): void {
    if (!open) return;
    const count = top?.items.length ?? 0;
    const forward = event.key === "ArrowRight" || event.key === "ArrowDown" || (event.key === "Tab" && !event.shiftKey);
    const backward = event.key === "ArrowLeft" || event.key === "ArrowUp" || (event.key === "Tab" && event.shiftKey);
    if (event.key === "Escape") close();
    else if (event.key === "Backspace" || (event.key === "ArrowLeft" && event.altKey)) back();
    else if (/^[1-9]$/.test(event.key) && Number(event.key) <= count) activateFromKeys(Number(event.key) - 1);
    else if (forward) step(1);
    else if (backward) step(-1);
    else if (event.key === "Enter" || event.key === " ") {
      if (hovered?.kind === "item") activateFromKeys(hovered.index);
      else if (hovered?.kind === "hub") back();
    } else return;
    event.preventDefault();
    event.stopPropagation();
  }

  $effect(() => {
    const onresize = () => close();
    const onblur = () => {
      if (mode === "drag") mode = "click";
    };
    addEventListener("keydown", onkey, true);
    addEventListener("resize", onresize);
    addEventListener("blur", onblur);
    return () => {
      removeEventListener("keydown", onkey, true);
      removeEventListener("resize", onresize);
      removeEventListener("blur", onblur);
    };
  });
</script>

<div
  bind:this={layer}
  class="radial-layer"
  class:open
  role="menu"
  tabindex="-1"
  aria-label={label}
  aria-hidden={!open}
  aria-activedescendant={activeId}
  {onpointermove}
  {onpointerdown}
  {onpointerup}
  oncontextmenu={(event) => event.preventDefault()}
>
  <svg class="radial-trail" aria-hidden="true">
    {#each trail as [from, to], index (index)}
      <line x1={from[0]} y1={from[1]} x2={to[0]} y2={to[1]} class="trail-line" />
    {/each}
  </svg>
  {#each shown as ring (ring.key)}
    {const place = $derived(placeOf(ring))}
    {const isTop = $derived(!ring.leaving && ring === top)}
    {const depth = $derived(stack.indexOf(ring))}
    {const count = $derived(ring.items.length)}
    {const angles = $derived(itemAngles(count))}
    {const span = $derived(wedgeSpan(count))}
    {const crumbs = $derived(crumbsOf(ring))}
    {const chosen = $derived(ring.chosen === null ? undefined : ring.items[ring.chosen])}
    <div
      class="radial-ring"
      class:top={isTop}
      class:parent={!ring.leaving && !isTop}
      class:leaving={ring.leaving}
      class:caption-above={isTop && above}
      style:left="{place[0]}px"
      style:top="{place[1]}px"
      style:--ring-size="{SIZE}px"
      style:--disc-hole="{INNER - 3}px"
    >
      <div class="radial-disc"></div>
      <svg class="radial-svg" aria-hidden={!isTop} viewBox="{-OUTER} {-OUTER} {SIZE} {SIZE}" width={SIZE} height={SIZE}>
        {#each ring.items as item, index (index)}
          {const angle = $derived(angles[index] ?? 0)}
          {const [ix, iy] = $derived(polar(ICON_R, angle))}
          {const [kx, ky] = $derived(polar(OUTER - 11, angle))}
          {const hover = $derived(isTop && hovered?.kind === "item" && hovered.index === index)}
          <g
            id={wedgeId(ring, index)}
            class="wedge"
            class:disabled={item.disabled}
            class:danger={item.danger}
            class:checked={item.checked}
            class:hover
            class:pressed={isTop && pressed === index}
            role={item.checked === undefined ? "menuitem" : "menuitemcheckbox"}
            aria-label={item.label}
            aria-checked={item.checked}
            aria-disabled={item.disabled}
            aria-haspopup={item.children ? "menu" : undefined}
          >
            <path d={wedgePath(angle, span)} class="wedge-bg" />
            {#if item.children}
              <path d={branchMarkPath(angle)} class="branch-mark" />
            {/if}
            <g transform="translate({ix} {iy - 7})" class="wedge-icon">
              <RadialVisual {item} />
              {#if item.checked}
                <circle cx="11" cy="-10" r="3.2" class="check-dot" />
              {/if}
            </g>
            <text x={ix} y={iy + 14} text-anchor="middle" font-size={LABEL_SIZE} class="wedge-label">{item.label}</text>
            {#if count > 1 && index < 9}
              <text x={kx} y={ky + 3} text-anchor="middle" font-size={KEY_SIZE} class="wedge-key">{index + 1}</text>
            {/if}
          </g>
        {/each}
        <g class="hub" class:hover={isTop && hovered?.kind === "hub"}>
          <circle r={HUB} class="hub-bg" />
          <g transform="translate(-8 -8)">
            <ChartIcon name={depth > 0 ? "back" : "close"} size={16} />
          </g>
        </g>
        <path
          class="notch"
          d={isTop && hovered?.kind === "item" ? notchPath(hovered.angle) : ""}
        />
      </svg>
      {#if crumbs}
        <div class="radial-caption">{crumbs}</div>
      {/if}
      {#if chosen}
        <button
          class="bead"
          type="button"
          tabindex="-1"
          data-bead={depth}
          style:--bead-size="{BEAD * 2}px"
          aria-label="Back to {ring.title || 'the first ring'}"
          title="Back to {ring.title || 'the first ring'}"
        >
          <svg viewBox="-12 -12 24 24" width="22" height="22" overflow="visible" aria-hidden="true">
            <RadialVisual item={chosen} />
          </svg>
        </button>
      {/if}
    </div>
  {/each}
  <p class="visually-hidden" aria-live="polite">{announcement}</p>
</div>

<style>
  .radial-layer {
    position: fixed;
    z-index: 50;
    inset: 0;
    display: none;
    cursor: default;
    user-select: none;
    outline: none;
  }

  .radial-layer.open {
    display: block;
  }

  .radial-trail {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
  }

  .trail-line {
    stroke: var(--text-muted);
    stroke-width: 1.25;
    stroke-dasharray: 2 4;
  }

  .radial-ring {
    position: absolute;
    width: var(--ring-size);
    height: var(--ring-size);
    margin: calc(var(--ring-size) / -2) 0 0 calc(var(--ring-size) / -2);
    animation: ring-enter var(--duration-base) var(--ease-out);
    transition:
      scale var(--duration-base) var(--ease-out),
      opacity var(--duration-base) var(--ease-out),
      left var(--duration-base) var(--ease-out),
      top var(--duration-base) var(--ease-out);
  }

  .radial-ring.leaving {
    scale: 0.9;
    opacity: 0;
    transition-duration: var(--duration-fast);
    transition-timing-function: var(--ease-in);
    pointer-events: none;
  }

  .radial-ring.parent {
    pointer-events: none;
  }

  .radial-disc,
  .radial-svg {
    transition:
      scale var(--duration-base) var(--ease-out),
      opacity var(--duration-fast) var(--ease-out);
  }

  .radial-ring.parent > .radial-disc,
  .radial-ring.parent > .radial-svg,
  .radial-ring.parent > .radial-caption {
    scale: 0.2;
    opacity: 0;
    pointer-events: none;
  }

  .radial-disc {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: var(--glass);
    box-shadow:
      var(--shadow-pop),
      0 0 0 1px var(--border-strong) inset;
    backdrop-filter: blur(16px) saturate(1.2);
    mask: radial-gradient(circle, transparent var(--disc-hole), #000 calc(var(--disc-hole) + 1px));
  }

  .radial-svg {
    position: absolute;
    inset: 0;
    overflow: visible;
  }

  .wedge {
    color: var(--text-muted);
    cursor: pointer;
  }

  .wedge-bg {
    fill: transparent;
    transition: fill var(--duration-fast) linear;
  }

  .wedge.hover {
    color: var(--text);
  }

  .wedge.hover .wedge-bg {
    fill: color-mix(in srgb, var(--text) 11%, transparent);
  }

  .wedge.pressed {
    color: var(--accent-contrast);
  }

  .wedge.pressed .wedge-bg {
    fill: var(--accent);
  }

  .wedge.checked {
    color: var(--text);
  }

  .wedge.danger.hover {
    color: var(--danger);
  }

  .wedge.danger.hover .wedge-bg {
    fill: color-mix(in srgb, var(--danger) 16%, transparent);
  }

  .wedge.disabled {
    opacity: 0.32;
    cursor: default;
  }

  .wedge.disabled .wedge-bg {
    fill: transparent;
  }

  .wedge-label {
    fill: currentColor;
    font-family: var(--font-ui);
    font-weight: var(--weight-medium);
  }

  .wedge.checked .wedge-label {
    font-weight: var(--weight-strong);
  }

  .wedge-key {
    fill: var(--text-faint);
    font-family: var(--font-ui);
  }

  .check-dot {
    fill: var(--success);
    stroke: var(--surface-raised);
    stroke-width: 1.5;
  }

  .branch-mark {
    fill: none;
    stroke: var(--text-faint);
    stroke-width: 1.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .wedge.hover .branch-mark {
    stroke: var(--text);
  }

  .hub {
    color: var(--text-muted);
    cursor: pointer;
  }

  .hub :global(svg) {
    stroke-width: 2.4;
  }

  .hub-bg {
    fill: var(--surface-raised);
    stroke: var(--border-strong);
    stroke-width: 1;
  }

  .hub.hover {
    color: var(--text);
  }

  .hub.hover .hub-bg {
    fill: var(--surface-hover);
  }

  .notch {
    fill: none;
    stroke: var(--text);
    stroke-width: 2.5;
    stroke-linecap: round;
  }

  .radial-caption {
    position: absolute;
    top: calc(100% + var(--space-2));
    left: 50%;
    translate: -50% 0;
    padding: calc(var(--space-1) / 2) var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--glass);
    box-shadow: var(--shadow-pop);
    color: var(--text);
    font-size: var(--fs-xs);
    font-weight: var(--weight-medium);
    white-space: nowrap;
    backdrop-filter: blur(12px);
  }

  .radial-ring.caption-above .radial-caption {
    top: auto;
    bottom: calc(100% + var(--space-2));
  }

  .bead {
    position: absolute;
    top: 50%;
    left: 50%;
    display: grid;
    place-items: center;
    width: var(--bead-size);
    height: var(--bead-size);
    margin: calc(var(--bead-size) / -2) 0 0 calc(var(--bead-size) / -2);
    padding: 0;
    border: 1px solid var(--border-strong);
    border-radius: 50%;
    background: var(--surface-raised);
    box-shadow: var(--shadow-pop);
    color: var(--text);
    cursor: pointer;
    opacity: 0;
    scale: 0.4;
    pointer-events: none;
    transition:
      scale var(--duration-base) var(--ease-out),
      opacity var(--duration-base) var(--ease-out),
      background var(--duration-fast);
  }

  .radial-ring.parent > .bead {
    opacity: 1;
    scale: 1;
    pointer-events: auto;
  }

  .bead:hover {
    background: var(--surface-hover);
  }

  @keyframes ring-enter {
    from {
      scale: 0.55;
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .radial-ring,
    .radial-disc,
    .radial-svg,
    .bead {
      animation: none;
      transition: none;
    }
  }
</style>
