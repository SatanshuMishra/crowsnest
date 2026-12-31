<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Board from "../components/chart/Board.svelte";
  import Dock from "../components/chart/Dock.svelte";
  import InspectorPanel from "../components/chart/InspectorPanel.svelte";
  import LabelEditor from "../components/chart/LabelEditor.svelte";
  import LibraryPanel from "../components/chart/LibraryPanel.svelte";
  import MapPicker from "../components/chart/MapPicker.svelte";
  import PageBar from "../components/chart/PageBar.svelte";
  import PlanHeader from "../components/chart/PlanHeader.svelte";
  import PresentBar from "../components/chart/PresentBar.svelte";
  import Radial from "../components/chart/Radial.svelte";
  import Readout from "../components/chart/Readout.svelte";
  import ShareSheet from "../components/chart/ShareSheet.svelte";
  import ShipPicker from "../components/chart/ShipPicker.svelte";
  import ShortcutsSheet from "../components/chart/ShortcutsSheet.svelte";
  import ToolOptions from "../components/chart/ToolOptions.svelte";
  import ZoomHud from "../components/chart/ZoomHud.svelte";
  import Button from "../components/ui/Button.svelte";
  import {
    copySelection,
    deleteSelection,
    duplicateSelection,
    gotoPage,
    newPage,
    nudge,
    paste,
    rotateSelection,
    selectAll,
    setDraft,
    setTool,
    toggleLayer,
  } from "../lib/chart/actions";
  import { battleInfo, sameBattle } from "../lib/chart/battle";
  import { board, boardTools, clientFromWorld, fit, zoomCentre, type BoardContext } from "../lib/chart/board.svelte";
  import { chartCatalog } from "../lib/chart/catalog.svelte";
  import { chrome, setPresent, stopRename } from "../lib/chart/chrome.svelte";
  import { centreOf } from "../lib/chart/elements";
  import { clamp } from "../lib/chart/geometry";
  import { copyPageImage } from "../lib/chart/image";
  import { keyAction, type KeyAction } from "../lib/chart/keys";
  import { openBoardMenu } from "../lib/chart/menus";
  import { overlays } from "../lib/chart/overlays.svelte";
  import { layoutTier, panelsForTier, type LayoutTier } from "../lib/chart/panels";
  import { chart } from "../lib/chart/store.svelte";
  import type { Point } from "../lib/chart/types";
  import { app } from "../lib/state.svelte";
  import { toasts } from "../lib/toast.svelte";
  import { onBeforeClose } from "../lib/window";

  type RoomState = "loading" | "noInstall" | "unreadable" | "ready";
  type PanelPlace = "column" | "float" | "closed";

  const OPENING_HINT = "Right-click the map to open the board menu. Hold the button and flick for speed.";
  const HINT_LIFE_MS = 5000;
  const KEYBOARD_MENU_INSET = 40;
  const TEXT_ENTRY = "input, textarea, select, [contenteditable]";
  const CONTROLS =
    "button, a[href], summary, [role=button], [role=menuitem], [role=tab], [role=option], [role=switch], [role=checkbox], [role=radio]";
  const ACTIVATION_KEYS: ReadonlySet<string> = new Set(["Enter", " "]);

  const id = $props.id();
  const firstTier = layoutTier(window.innerWidth);
  if (firstTier !== "wide") chart.setUi({ panels: panelsForTier(chart.ui.panels, "wide", firstTier) });

  let tier = $state<LayoutTier>(firstTier);
  let hintText = $state(OPENING_HINT);
  let hintShown = $state(false);
  let hintTimer: ReturnType<typeof setTimeout> | undefined;
  let lastHint = boardTools.hint;

  const room = $derived.by((): RoomState => {
    const state = chartCatalog.state;
    if (state === "loading" || chart.status === "loading") return "loading";
    if (state === "ready") return "ready";
    return state === "noInstall" ? "noInstall" : "unreadable";
  });
  const ui = $derived(chart.ui);
  const plan = $derived(chart.plan);
  const present = $derived(ui.present);
  const libraryPlace = $derived<PanelPlace>(
    present || !ui.panels.library ? "closed" : tier === "wide" ? "column" : "float",
  );
  const inspectorPlace = $derived<PanelPlace>(
    present || !ui.panels.inspector ? "closed" : tier === "compact" ? "float" : "column",
  );

  $effect(() => {
    const next = battleInfo(app.snapshot, chartCatalog.index);
    untrack(() => {
      if (!sameBattle(chart.ui.battle, next)) chart.setUi({ battle: next });
    });
  });

  $effect(() => {
    if (room === "ready") untrack(() => showHint(OPENING_HINT));
  });

  $effect(() => {
    const text = board.hint;
    if (!text || text === lastHint) return;
    lastHint = text;
    untrack(() => showHint(text));
  });

  onMount(() => {
    void open();
    const stopWaiting = onBeforeClose(() => chart.flush());
    return () => {
      stopWaiting();
      clearTimeout(hintTimer);
      overlays.closeAll();
      boardTools.cancelGesture();
      boardTools.setSpace(false);
      void chart.flush();
    };
  });

  async function open(): Promise<void> {
    if (chartCatalog.state !== "ready") await chartCatalog.load();
    if (chart.status === "loading") await chart.load();
    if (chartCatalog.state === "ready") void chartCatalog.refreshLayouts();
  }

  function showMonitor(): void {
    app.view = "monitor";
  }

  function showSettings(): void {
    app.view = "settings";
  }

  function showHint(text: string): void {
    hintText = text;
    hintShown = text !== "";
    clearTimeout(hintTimer);
    if (chart.ui.tool === "select" && !boardTools.busy) {
      hintTimer = setTimeout(() => (hintShown = false), HINT_LIFE_MS);
    }
  }

  function onResize(): void {
    const next = layoutTier(window.innerWidth);
    if (next === tier) return;
    chart.setUi({ panels: panelsForTier(chart.ui.panels, tier, next) });
    tier = next;
  }

  function typing(target: EventTarget | null): boolean {
    return target instanceof Element && target.closest(TEXT_ENTRY) !== null;
  }

  function activatesControl(event: KeyboardEvent): boolean {
    return ACTIVATION_KEYS.has(event.key) && event.target instanceof Element && event.target.closest(CONTROLS) !== null;
  }

  function onKeyDown(event: KeyboardEvent): void {
    if (room !== "ready" || event.defaultPrevented || overlays.anyOpen) return;
    if (typing(event.target) || activatesControl(event)) return;
    const action = keyAction(
      { key: event.key, mod: event.ctrlKey || event.metaKey, shift: event.shiftKey, alt: event.altKey },
      { tool: chart.ui.tool, present: chart.ui.present, side: chart.ui.draft.side },
    );
    if (!action) return;
    event.preventDefault();
    run(action);
  }

  function onContextMenu(event: MouseEvent): void {
    if (!typing(event.target)) event.preventDefault();
  }

  function run(action: KeyAction): void {
    switch (action.kind) {
      case "undo":
        chart.undo();
        return;
      case "redo":
        chart.redo();
        return;
      case "copy":
        copySelection();
        return;
      case "cut":
        copySelection(true);
        return;
      case "paste":
        paste(boardTools.pointer);
        return;
      case "copyImage":
        if (chart.page) void copyImage();
        return;
      case "duplicate":
        duplicateSelection();
        return;
      case "selectAll":
        selectAll();
        return;
      case "newPlan":
        overlays.openMapPicker({ planId: null });
        return;
      case "nextPhase":
        newPage("next");
        return;
      case "escape":
        escape();
        return;
      case "finishPath":
        boardTools.finishPath();
        return;
      case "deleteBack":
        if (!boardTools.popPathPoint()) deleteSelection();
        return;
      case "delete":
        deleteSelection();
        return;
      case "nudge":
        nudge(action.dx, action.dy);
        return;
      case "page":
        gotoPage(action.delta);
        return;
      case "present":
        if (!action.on || chart.plan) setPresent(action.on);
        return;
      case "boardMenu":
        openKeyboardMenu();
        return;
      case "rotate":
        rotateSelection(action.degrees);
        return;
      case "zoom":
        zoomCentre(action.factor);
        return;
      case "fit":
        fit();
        return;
      case "shortcuts":
        overlays.openSheet("shortcuts");
        return;
      case "layer":
        toggleLayer(action.layer);
        return;
      case "draftSide":
        setDraft({ side: action.side });
        return;
      case "shipClass":
        setDraft({ cls: action.cls, shipId: null });
        return;
      case "tool":
        if (action.tool === "ship") setDraft({ oneShot: false });
        setTool(action.tool);
        return;
    }
  }

  function escape(): void {
    if (chrome.renaming) {
      stopRename();
    } else if (boardTools.cancelGesture()) {
      return;
    } else if (chart.ui.tool === "ruler" && boardTools.clearRulers()) {
      return;
    } else if (chart.ui.present) {
      setPresent(false);
    } else if (chart.ui.tool !== "select") {
      setTool("select");
    } else if (chart.ui.selection.length) {
      chart.setUi({ selection: [] });
    } else {
      boardTools.clearRulers();
    }
  }

  function onBoardMenu(context: BoardContext): void {
    openBoardMenu({ ...context, dragging: true });
  }

  function openKeyboardMenu(): void {
    const svg = board.svg;
    const map = chart.currentMap;
    if (!svg || !map || !chart.page) return;
    const list = chart.selected;
    const middle: Point = [map.imageKm / 2, map.imageKm / 2];
    const anchor = centreOf(list) ?? boardTools.pointer ?? middle;
    const [x, y] = clientFromWorld(anchor);
    const rect = svg.getBoundingClientRect();
    openBoardMenu({
      clientX: clamp(x, rect.left + KEYBOARD_MENU_INSET, rect.right - KEYBOARD_MENU_INSET),
      clientY: clamp(y, rect.top + KEYBOARD_MENU_INSET, rect.bottom - KEYBOARD_MENU_INSET),
      world: anchor,
      id: list[0]?.id ?? null,
      pointerId: null,
      dragging: false,
    });
  }

  function reasonOf(error: unknown): string {
    if (error instanceof Error && error.message) return error.message;
    return typeof error === "string" && error.trim() ? error : "The picture could not be made.";
  }

  async function copyImage(): Promise<void> {
    try {
      await copyPageImage();
      toasts.show({ title: "Image copied", body: "This page, ready to paste into Discord." });
    } catch (error) {
      toasts.show({
        tone: "error",
        title: "Copy failed",
        body: reasonOf(error),
        action: { label: "Try again", run: () => void copyImage() },
      });
    }
  }
</script>

<svelte:window onkeydown={onKeyDown} onresize={onResize} oncontextmenu={onContextMenu} />

{#if room === "ready"}
  <div class="chart-room" data-library={libraryPlace} data-inspector={inspectorPlace} data-present={present}>
    <aside class="library" aria-label="Plans">
      <LibraryPanel />
    </aside>
    <main class="workspace">
      {#if !present}
        <PlanHeader onmonitor={showMonitor} />
      {/if}
      <Board oncontextmenu={onBoardMenu}>
        {#if !plan}
          <div class="board-empty">
            <p>Start a plan by choosing a map and its layout.</p>
            <Button variant="primary" onclick={() => overlays.openMapPicker({ planId: null })}>New plan</Button>
          </div>
        {:else if present}
          <div class="present-slot">
            <PresentBar />
          </div>
        {:else}
          <div class="dock-slot">
            <Dock />
          </div>
          <div class="options-slot">
            <ToolOptions />
          </div>
          <p class={["board-hint", { visible: hintShown }]} aria-live="polite">{hintText}</p>
          <div class="hud hud-left" aria-live="off">
            <Readout />
          </div>
        {/if}
        {#if plan}
          <div class="hud hud-right">
            <ZoomHud />
          </div>
        {/if}
      </Board>
      {#if !present}
        <PageBar />
      {/if}
    </main>
    <aside class="inspector" aria-label="Inspector">
      <InspectorPanel />
    </aside>
  </div>
  <Radial />
  <ShipPicker />
  <MapPicker />
  <LabelEditor />
  <ShareSheet />
  <ShortcutsSheet />
{:else}
  <section class="state" aria-labelledby="{id}-title">
    <div class="panel" aria-live="polite" aria-busy={room === "loading"}>
      {#if room === "loading"}
        <h1 id="{id}-title">Opening the Chart room</h1>
        <p>Reading the maps and ships from the game files, and your saved plans.</p>
      {:else if room === "noInstall"}
        <h1 id="{id}-title">Choose the game folder</h1>
        <p>
          The Chart room draws its maps and ships from the World of Warships game files. Crowsnest has no game folder
          yet, so there is nothing to draw.
        </p>
        <div class="actions">
          <Button variant="primary" onclick={showSettings}>Open settings</Button>
        </div>
      {:else}
        <h1 id="{id}-title">The game files could not be read</h1>
        {#if chartCatalog.error}
          <p>Crowsnest could not load the maps and ships for the Chart room. Try again, or check the game folder in Settings.</p>
          <p class="reason">{chartCatalog.error}</p>
        {:else}
          <p>
            Crowsnest found the game folder but could not read the maps and ships in it. Try again once the game has
            finished updating, or check the game folder in Settings.
          </p>
        {/if}
        <div class="actions">
          <Button variant="primary" onclick={() => void open()}>Try again</Button>
          <Button onclick={showSettings}>Open settings</Button>
        </div>
      {/if}
    </div>
  </section>
{/if}

<style>
  .chart-room {
    --library-column: 0;
    --inspector-column: 0;
    position: relative;
    display: grid;
    grid-template-columns: var(--library-column) minmax(0, 1fr) var(--inspector-column);
    grid-template-rows: minmax(0, 1fr);
    height: 100%;
    min-height: 0;
    overflow: clip;
  }

  .chart-room[data-library="column"] {
    --library-column: var(--nav-width);
  }

  .chart-room[data-inspector="column"] {
    --inspector-column: var(--inspector-width);
  }

  .library,
  .inspector {
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    background: var(--bg);
    visibility: hidden;
  }

  .library {
    grid-column: 1;
  }

  .inspector {
    grid-column: 3;
  }

  .chart-room:not([data-library="closed"]) .library {
    border-right: 1px solid var(--border);
    visibility: visible;
  }

  .chart-room:not([data-inspector="closed"]) .inspector {
    border-left: 1px solid var(--border);
    visibility: visible;
  }

  .chart-room[data-library="float"] .library {
    position: absolute;
    z-index: 30;
    inset: 0 auto 0 0;
    width: var(--nav-width);
    box-shadow: var(--shadow-pop);
  }

  .chart-room[data-inspector="float"] .inspector {
    position: absolute;
    z-index: 30;
    inset: var(--plan-header-height) 0 0 auto;
    width: var(--inspector-width);
    border-top: 1px solid var(--border);
    box-shadow: var(--shadow-pop);
  }

  .workspace {
    display: flex;
    grid-column: 2;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .dock-slot,
  .options-slot {
    position: absolute;
    z-index: 5;
    top: var(--space-3);
  }

  .dock-slot {
    left: var(--space-3);
  }

  .options-slot {
    left: calc(var(--space-3) * 2 + var(--dock-button) + var(--space-2));
    max-width: calc(100% - var(--dock-button) - var(--space-2) - var(--space-3) * 4 - 140px);
  }

  .board-hint {
    position: absolute;
    z-index: 4;
    bottom: calc(var(--space-3) + var(--dock-button) + var(--space-2));
    left: 50%;
    max-width: min(42rem, calc(100% - 22rem));
    margin: 0;
    padding: var(--space-1) var(--space-3);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--glass);
    box-shadow: var(--shadow-pop);
    color: var(--text-muted);
    font-size: var(--fs-xs);
    text-align: center;
    opacity: 0;
    translate: -50% var(--space-1);
    pointer-events: none;
    backdrop-filter: blur(14px) saturate(1.2);
    transition:
      opacity var(--duration-base) var(--ease-out),
      translate var(--duration-base) var(--ease-out);
  }

  .board-hint.visible {
    opacity: 1;
    translate: -50% 0;
  }

  .hud {
    position: absolute;
    z-index: 4;
    bottom: var(--space-3);
  }

  .hud-left {
    left: var(--space-3);
    pointer-events: none;
  }

  .hud-right {
    right: var(--space-3);
  }

  .present-slot {
    position: absolute;
    z-index: 6;
    inset: 0;
    pointer-events: none;
  }

  .board-empty {
    position: absolute;
    z-index: 4;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    padding: var(--space-5);
    pointer-events: none;
  }

  .board-empty > :global(*) {
    pointer-events: auto;
  }

  .board-empty p {
    margin: 0;
    color: var(--text);
    font-size: var(--fs-md);
    text-align: center;
  }

  .state {
    display: grid;
    height: 100%;
    place-items: center;
    padding: var(--space-6) var(--space-5) calc(var(--space-6) * 2);
    overflow: auto;
  }

  .panel {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-3);
    width: min(100%, var(--measure));
  }

  h1 {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-weight: var(--weight-strong);
    letter-spacing: var(--tracking-display);
  }

  .panel p {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-md);
  }

  .panel .reason {
    color: var(--text);
    font-size: var(--fs-sm);
    overflow-wrap: anywhere;
  }

  .actions {
    display: flex;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }
</style>
