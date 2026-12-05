<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import { chartActions } from "../../lib/chart/actions";
  import {
    board,
    boardTools,
    clientFromWorld,
    fit,
    hitOf,
    panBy,
    resizeBoard,
    worldFromClient,
    zoomAt,
    type BoardContext,
  } from "../../lib/chart/board.svelte";
  import { loadMapArt, type MapArt as LoadedArt } from "../../lib/chart/map-art";
  import { overlays } from "../../lib/chart/overlays.svelte";
  import { colorVar, onionGhosts, tweenedPoses } from "../../lib/chart/render";
  import { chart } from "../../lib/chart/store.svelte";
  import type { PointerInput } from "../../lib/chart/tools.svelte";
  import type { PlanElement, ShipElement, TextElement } from "../../lib/chart/types";
  import CapsLayer from "./board/CapsLayer.svelte";
  import DraftLayer from "./board/DraftLayer.svelte";
  import InkLayer from "./board/InkLayer.svelte";
  import LaserLayer from "./board/LaserLayer.svelte";
  import MapArt from "./board/MapArt.svelte";
  import MapFrame from "./board/MapFrame.svelte";
  import MapGrid from "./board/MapGrid.svelte";
  import OnionLayer from "./board/OnionLayer.svelte";
  import PlanLayer from "./board/PlanLayer.svelte";
  import RulerMark from "./board/RulerMark.svelte";
  import SelectionLayer from "./board/SelectionLayer.svelte";
  import TextEditor from "./board/TextEditor.svelte";

  interface Props {
    oncontextmenu?: (request: BoardContext) => void;
    label?: string;
    children?: Snippet;
  }

  let { oncontextmenu, label = "Tactics board", children }: Props = $props();

  const SPACE_OWNERS =
    "button, input, textarea, select, a[href], [contenteditable], [role=button], [role=menuitem], [role=menuitemradio], [role=menuitemcheckbox], [role=option], [role=tab], [role=switch], [role=checkbox], [role=radio], [role=slider]";

  const ui = $derived(chart.ui);
  const tool = $derived(ui.tool);
  const layers = $derived(ui.layers);
  const selection = $derived(ui.selection);
  const place = $derived(`${ui.planId ?? ""}/${ui.pageId ?? ""}`);
  const plan = $derived(chart.plan);
  const page = $derived(chart.page);
  const map = $derived(chart.currentMap);
  const mode = $derived(chart.currentMode);
  const index = $derived(chart.catalog.index);
  const k = $derived(board.view.k);
  const transform = $derived(`translate(${board.view.x} ${board.view.y}) scale(${k})`);
  const elements = $derived(page?.elements ?? []);
  const selected = $derived(new Set(selection));
  const tween = $derived(board.tween);
  const poses = $derived(tween ? tweenedPoses(elements, tween.from, tween.eased) : null);
  const chosen = $derived(poses ? [] : elements.filter((element) => selected.has(element.id)));
  const previous = $derived.by((): PlanElement[] | null => {
    const at = plan && ui.pageId ? plan.pageIds.indexOf(ui.pageId) : -1;
    const before = at > 0 ? plan?.pageIds[at - 1] : undefined;
    return before ? (chart.library.pages[before]?.elements ?? null) : null;
  });
  const ghosts = $derived(layers.onion && !ui.present && previous ? onionGhosts(previous, elements, layers.enemies) : []);
  const editing = $derived.by((): TextElement | null => {
    const edit = boardTools.editing;
    const element = edit ? chart.elementById(edit.id) : null;
    return element?.kind === "text" ? element : null;
  });

  let art = $state.raw<LoadedArt | null>(null);
  const currentArt = $derived(art && map && art.mapId === map.id ? art : null);

  $effect(() => {
    const id = map?.id;
    if (!id) return;
    let live = true;
    void loadMapArt(id).then((loaded) => {
      if (live) art = loaded;
    });
    return () => {
      live = false;
    };
  });

  $effect(() => {
    if (map?.id) untrack(() => fit(false));
  });

  $effect(() => {
    const current = tool;
    untrack(() => boardTools.toolChanged(current));
  });

  $effect(() => {
    if (place) untrack(() => boardTools.clearRulers());
  });

  $effect(() => {
    if (!ui.keepRulers) untrack(() => boardTools.keepLastRuler());
  });

  $effect(() => {
    board.hint = boardTools.hint;
  });

  function inputOf(event: MouseEvent): PointerInput {
    return {
      client: [event.clientX, event.clientY],
      world: worldFromClient(event.clientX, event.clientY),
      button: event.button,
      shift: event.shiftKey,
      alt: event.altKey,
      mod: event.ctrlKey || event.metaKey,
      hit: hitOf(event.target),
    };
  }

  function track(): void {
    board.pointer = boardTools.pointer;
  }

  function onPointerDown(event: PointerEvent & { currentTarget: SVGSVGElement }): void {
    const input = inputOf(event);
    const result = boardTools.press(input);
    track();
    if (event.button === 2) {
      event.preventDefault();
      boardTools.finishPath();
      const world = boardTools.pointer;
      const id = input.hit.id ?? input.hit.handle?.id ?? null;
      if (world) oncontextmenu?.({ clientX: event.clientX, clientY: event.clientY, world, id, pointerId: event.pointerId });
      return;
    }
    if (result === "none") return;
    if (result === "pan") event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function onPointerMove(event: PointerEvent): void {
    boardTools.move(inputOf(event));
    track();
  }

  function onPointerUp(event: PointerEvent): void {
    boardTools.release(inputOf(event));
    track();
  }

  function onDoubleClick(event: MouseEvent): void {
    const ship = boardTools.doubleClick(inputOf(event));
    if (ship) pickShip(ship);
  }

  function pickShip(ship: ShipElement): void {
    const [x, y] = clientFromWorld([ship.x, ship.y]);
    overlays.openShipPicker({
      at: [x + 18, y - 10],
      side: ship.side,
      cls: ship.cls,
      onPick: (shipId) => chartActions.assignShip(ship.id, shipId),
    });
  }

  function ownsSpace(target: EventTarget | null): boolean {
    return target instanceof Element && target.closest(SPACE_OWNERS) !== null;
  }

  function onKeyDown(event: KeyboardEvent): void {
    if (event.key !== " " || overlays.anyOpen || ownsSpace(event.target)) return;
    event.preventDefault();
    if (!event.repeat) boardTools.setSpace(true);
  }

  function onKeyUp(event: KeyboardEvent): void {
    if (event.key === " ") boardTools.setSpace(false);
  }

  const observeSize: Attachment<HTMLDivElement> = (node) => {
    const observer = new ResizeObserver(([entry]) => {
      if (entry) resizeBoard(entry.contentRect.width, entry.contentRect.height);
    });
    observer.observe(node);
    return () => observer.disconnect();
  };

  const bindSvg: Attachment<SVGSVGElement> = (node) => {
    node.tabIndex = 0;
    board.svg = node;
    return () => {
      if (board.svg === node) board.svg = null;
    };
  };

  const wheelZoom: Attachment<SVGSVGElement> = (node) => {
    const onWheel = (event: WheelEvent): void => {
      event.preventDefault();
      if (event.ctrlKey || Math.abs(event.deltaY) >= Math.abs(event.deltaX)) {
        zoomAt(Math.exp(-event.deltaY * (event.ctrlKey ? 0.01 : 0.0018)), event.clientX, event.clientY);
      } else {
        panBy(-event.deltaX, -event.deltaY);
      }
      boardTools.move(inputOf(event));
      track();
    };
    node.addEventListener("wheel", onWheel, { passive: false });
    return () => node.removeEventListener("wheel", onWheel);
  };
</script>

<svelte:window onkeydown={onKeyDown} onkeyup={onKeyUp} onblur={() => boardTools.setSpace(false)} />

<div
  class="board"
  data-tool={tool}
  data-space={boardTools.space ? "true" : undefined}
  data-panning={boardTools.panning ? "true" : undefined}
  {@attach observeSize}
>
  <svg
    class="board-svg"
    role="application"
    aria-label={label}
    {@attach bindSvg}
    {@attach wheelZoom}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={() => boardTools.cancelGesture()}
    onpointerleave={() => boardTools.leave()}
    ondblclick={onDoubleClick}
    oncontextmenu={(event) => event.preventDefault()}
  >
    {#if map && plan && page}
      <g class="world" {transform}>
        <MapArt images={currentArt?.images ?? []} size={map.imageKm} muted={ui.mapTone === "muted"} />
        <MapFrame {map} />
        {#if layers.grid}
          <MapGrid {map} {k} />
        {/if}
        {#if layers.caps}
          <CapsLayer caps={mode.caps} team={plan.team} {k} />
        {/if}
        <OnionLayer {ghosts} {k} />
        <PlanLayer {elements} {index} {layers} {selected} {k} hoverId={boardTools.hoverId} {poses} />
        <SelectionLayer list={chosen} {k} />
        <g class="rulers" pointer-events="none">
          {#each boardTools.rulers as ruler, position (position)}
            <RulerMark {ruler} {k} />
          {/each}
        </g>
        {#if layers.ink}
          <InkLayer strokes={page.ink} />
        {/if}
        <DraftLayer draft={boardTools.draft} {k} />
        <LaserLayer laser={boardTools.laser} {k} />
      </g>
    {/if}
  </svg>
  {#if editing}
    <TextEditor
      text={editing.text}
      size={editing.size}
      tone={colorVar(editing.color === "laser" ? "amber" : editing.color)}
      left={board.view.x + editing.at[0] * k - 6}
      top={board.view.y + editing.at[1] * k}
      onfinish={(text, commit) => boardTools.finishText(text, commit)}
    />
  {/if}
  {#if currentArt?.failed}
    <p class="map-status" role="status">The map picture could not be loaded. The plan still works.</p>
  {/if}
  {@render children?.()}
</div>

<style>
  .board {
    position: relative;
    flex: 1 1 auto;
    height: 100%;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    background: var(--board-bg);
    touch-action: none;
    user-select: none;
  }

  .board[data-tool="pan"],
  .board[data-space="true"] {
    cursor: grab;
  }

  .board[data-panning="true"] {
    cursor: grabbing;
  }

  .board[data-tool="ship"],
  .board[data-tool="laser"],
  .board[data-tool="eraser"] {
    cursor: none;
  }

  .board[data-tool="text"] {
    cursor: text;
  }

  .board:is(
      [data-tool="arrow"],
      [data-tool="curve"],
      [data-tool="line"],
      [data-tool="route"],
      [data-tool="area"],
      [data-tool="circle"],
      [data-tool="ruler"],
      [data-tool="ink"],
      [data-tool="marker"]
    ) {
    cursor: crosshair;
  }

  .board-svg {
    position: absolute;
    inset: 0;
    display: block;
    width: 100%;
    height: 100%;
    outline: none;
  }

  .board-svg:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  .board-svg :global(.halo-line) {
    fill: none;
    stroke: var(--plan-halo);
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .board-svg :global(.hit-stroke) {
    fill: none;
    stroke: transparent;
    stroke-width: 16px;
    pointer-events: stroke;
  }

  .board-svg :global(.hit-fill-box) {
    fill: transparent;
    pointer-events: all;
  }

  .board-svg :global(.el.hover .halo-line) {
    stroke: color-mix(in srgb, var(--plan-ink) 42%, transparent);
  }

  .map-status {
    position: absolute;
    z-index: 4;
    top: var(--space-3);
    right: var(--space-3);
    margin: 0;
    padding: var(--space-1) var(--space-3);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--glass);
    color: var(--text-muted);
    font-size: var(--fs-xs);
    pointer-events: none;
  }
</style>
