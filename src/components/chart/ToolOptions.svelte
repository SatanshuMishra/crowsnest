<script lang="ts">
  import { addFleet, clearPage, setDraft, setStyle, setTool, toggleLayer } from "../../lib/chart/actions";
  import { boardTools, clearRulers } from "../../lib/chart/board.svelte";
  import { roman } from "../../lib/chart/catalog.svelte";
  import { belowOf } from "../../lib/chart/chrome.svelte";
  import { DEFAULT_KNOTS } from "../../lib/chart/geometry";
  import { CLASSES } from "../../lib/chart/hulls";
  import { overlays } from "../../lib/chart/overlays.svelte";
  import {
    DASHES,
    DRAW_COLORS,
    DRAW_TOOLS,
    HEADS,
    INK_COLORS,
    LINE_TOOLS,
    LINE_WIDTHS,
    MARKERS,
    PEN_WIDTHS,
    TEXT_SIZES,
    withKey,
  } from "../../lib/chart/panels";
  import { chart, isDrawTool, type DrawStyle } from "../../lib/chart/store.svelte";
  import type { Side } from "../../lib/chart/types";
  import ChartIcon from "./ChartIcon.svelte";
  import ChartIconButton from "./ChartIconButton.svelte";
  import ChartSwitch from "./ChartSwitch.svelte";
  import ChoiceGroup, { type ChoiceOption } from "./ChoiceGroup.svelte";
  import ClassGlyph from "./ClassGlyph.svelte";
  import Swatches from "./Swatches.svelte";

  const SIDES: readonly ChoiceOption<Side>[] = [
    { value: "ally", label: "Friendly" },
    { value: "enemy", label: "Enemy" },
  ];
  const TOOL_CHOICES = DRAW_TOOLS.map((info) => ({ value: info.id, label: info.label, hint: info.key, icon: info.icon }));
  const MARKER_CHOICES = MARKERS.map((marker) => ({ ...marker, icon: marker.value }));
  const SIZE_CHOICES = TEXT_SIZES.map((size) => ({ value: size.value, label: size.label, text: size.short }));
  const WIDTH_CHOICES = LINE_WIDTHS.map((width) => ({ ...width, line: { width: width.value, pattern: "" } }));
  const PEN_CHOICES = PEN_WIDTHS.map((width) => ({ ...width, line: { width: width.value, pattern: "" } }));
  const DASH_CHOICES = DASHES.map((dash) => ({ value: dash.value, label: dash.label, line: { width: 2, pattern: dash.pattern } }));
  const HEAD_CHOICES = HEADS.map((head) => ({ value: head.value, label: head.label, icon: head.icon }));

  const catalog = chart.catalog;
  const tool = $derived(chart.ui.tool);
  const style = $derived(chart.ui.style);
  const draft = $derived(chart.ui.draft);
  const draftShip = $derived(catalog.shipById(draft.shipId));
  const drawing = $derived(isDrawTool(tool) ? tool : null);
  const lineish = $derived(drawing !== null && LINE_TOOLS.has(drawing));
  const inking = $derived(tool === "ink" || tool === "eraser" || tool === "laser");
  const shown = $derived(tool === "ship" || tool === "ruler" || drawing !== null || inking);
  const hasInk = $derived((chart.page?.ink.length ?? 0) > 0);

  function setInk(patch: Partial<Pick<DrawStyle, "inkColor" | "inkWidth">>) {
    chart.setUi({ style: { ...chart.ui.style, ...patch } });
  }

  function chooseShip(event: MouseEvent & { currentTarget: EventTarget & HTMLButtonElement }) {
    overlays.openShipPicker({
      at: belowOf(event.currentTarget),
      side: draft.side,
      cls: draft.cls,
      onPick: (shipId) => {
        const ship = catalog.shipById(shipId);
        if (ship) setDraft({ cls: ship.cls, shipId });
      },
    });
  }
</script>

{#if shown}
  <div class="tool-options" role="toolbar" aria-label="Tool options">
    {#if tool === "ship"}
      <ChoiceGroup compact label="Side" options={SIDES} value={draft.side} onchange={(side) => setDraft({ side })} />
      <div class="class-picks" role="group" aria-label="Class">
        {#each CLASSES as entry (entry.id)}
          <button
            type="button"
            class="class-pick"
            aria-pressed={draft.cls === entry.id}
            aria-label={entry.name}
            title={withKey(entry.name, entry.key)}
            onclick={() => setDraft({ cls: entry.id, shipId: null })}
          >
            <ClassGlyph cls={entry.id} side={draft.side} size={18} />
            <span class="key" aria-hidden="true">{entry.key}</span>
          </button>
        {/each}
      </div>
      <span class="divider" aria-hidden="true"></span>
      <button type="button" class="option-button" title="Place a named ship" aria-haspopup="dialog" onclick={chooseShip}>
        <ChartIcon name="search" size={16} />
        <span>{draftShip ? `${roman(draftShip.tier)} ${draftShip.name}` : "Any ship"}</span>
      </button>
      {#if draftShip}
        <ChartIconButton small icon="close" label="Place any ship" onclick={() => setDraft({ shipId: null })} />
      {/if}
      <button type="button" class="option-button" title="Add seven ships on your side" onclick={() => addFleet(draft.side)}>
        <ChartIcon name="group" size={16} />
        <span>Full fleet</span>
      </button>
    {:else if drawing}
      <ChoiceGroup compact label="Drawing tool" options={TOOL_CHOICES} value={drawing} onchange={setTool} />
      <span class="divider" aria-hidden="true"></span>
      <Swatches keys={DRAW_COLORS} value={style.color} onchange={(color) => setStyle({ color })} />
      {#if drawing === "marker"}
        <span class="divider" aria-hidden="true"></span>
        <ChoiceGroup compact label="Marker" options={MARKER_CHOICES} value={style.marker} onchange={(marker) => setStyle({ marker })} />
      {/if}
      {#if drawing === "text"}
        <span class="divider" aria-hidden="true"></span>
        <ChoiceGroup compact label="Size" options={SIZE_CHOICES} value={style.textSize} onchange={(textSize) => setStyle({ textSize })} />
      {/if}
      {#if lineish || drawing === "circle"}
        <span class="divider" aria-hidden="true"></span>
        <ChoiceGroup compact label="Width" options={WIDTH_CHOICES} value={style.width} onchange={(width) => setStyle({ width })} />
        <ChoiceGroup compact label="Line style" options={DASH_CHOICES} value={style.dash} onchange={(dash) => setStyle({ dash })} />
      {/if}
      {#if lineish && drawing !== "line"}
        <ChoiceGroup compact label="Ends" options={HEAD_CHOICES} value={style.head} onchange={(head) => setStyle({ head })} />
      {/if}
    {:else if tool === "ruler"}
      <ChartSwitch small label="Keep earlier rulers" checked={chart.ui.keepRulers} onchange={(keepRulers) => chart.setUi({ keepRulers })} />
      <button type="button" class="option-button" disabled={boardTools.rulers.length === 0} onclick={() => clearRulers()}>
        <ChartIcon name="close" size={16} />
        <span>Clear rulers</span>
      </button>
      <span class="option-note">Times use the ship you measure from, or {DEFAULT_KNOTS} kn.</span>
    {:else}
      {#if tool === "ink"}
        <Swatches label="Pen colour" keys={INK_COLORS} value={style.inkColor} onchange={(inkColor) => setInk({ inkColor })} />
        <ChoiceGroup compact label="Pen width" options={PEN_CHOICES} value={style.inkWidth} onchange={(inkWidth) => setInk({ inkWidth })} />
        <span class="divider" aria-hidden="true"></span>
      {:else if tool === "laser"}
        <span class="option-note">Nothing you point at is saved.</span>
        <span class="divider" aria-hidden="true"></span>
      {/if}
      <ChartSwitch small label="Show ink" checked={chart.ui.layers.ink} onchange={() => toggleLayer("ink")} />
      <button
        type="button"
        class="option-button"
        disabled={!hasInk}
        title={hasInk ? "Clear the ink on this page" : "This page has no ink"}
        onclick={() => clearPage("ink")}
      >
        <ChartIcon name="trash" size={16} />
        <span>Clear ink</span>
      </button>
    {/if}
  </div>
{/if}

<style>
  .tool-options {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    max-width: 100%;
    padding: 4px var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--glass);
    box-shadow: var(--shadow-pop);
    backdrop-filter: blur(14px) saturate(1.2);
    animation: rise var(--duration-base) var(--ease-out);
  }

  .divider {
    width: 1px;
    height: 18px;
    background: var(--border);
  }

  .class-picks {
    display: inline-flex;
    gap: 2px;
  }

  .class-pick {
    position: relative;
    display: grid;
    place-items: center;
    width: 30px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    cursor: pointer;
  }

  .class-pick:hover {
    background: var(--surface-hover);
  }

  .class-pick[aria-pressed="true"] {
    box-shadow: 0 0 0 1.5px var(--text) inset;
  }

  .key {
    position: absolute;
    right: 1px;
    bottom: -1px;
    color: var(--text-faint);
    font-size: calc(var(--fs-xs) * 0.75);
  }

  .option-button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target-min);
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text);
    font-size: var(--fs-xs);
    font-weight: var(--weight-medium);
    white-space: nowrap;
    cursor: pointer;
  }

  .option-button > :global(svg) {
    color: var(--text-muted);
  }

  .option-button:hover:not(:disabled) {
    background: var(--surface-hover);
  }

  .option-button:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .option-note {
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  @keyframes rise {
    from {
      opacity: 0;
      translate: 0 4px;
    }
  }
</style>
