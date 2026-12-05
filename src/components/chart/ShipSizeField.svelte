<script lang="ts">
  import { onDestroy } from "svelte";
  import { sizeAllShips } from "../../lib/chart/actions";
  import { clampShipSize, DEFAULT_SHIP_SIZE, SHIP_SIZE_MAX, SHIP_SIZE_MIN } from "../../lib/chart/render";
  import { chart } from "../../lib/chart/store.svelte";
  import Button from "../ui/Button.svelte";
  import InspectorField from "./InspectorField.svelte";

  interface Props {
    value: number | null;
    onchange: (size: number) => void;
  }

  let { value, onchange }: Props = $props();
  const id = $props.id();
  const mixed = $derived(value === null);
  const position = $derived(value ?? DEFAULT_SHIP_SIZE);
  const filled = $derived((position - SHIP_SIZE_MIN) / (SHIP_SIZE_MAX - SHIP_SIZE_MIN));
  let sliding = false;

  function startSliding(): void {
    if (sliding) return;
    sliding = true;
    chart.begin();
  }

  function stopSliding(): void {
    if (!sliding) return;
    sliding = false;
    chart.end();
  }

  function slide(event: Event & { currentTarget: EventTarget & HTMLInputElement }): void {
    startSliding();
    const size = clampShipSize(Number(event.currentTarget.value));
    if (size !== value) onchange(size);
  }

  function useForAll(): void {
    if (value !== null) sizeAllShips(value);
  }

  onDestroy(stopSliding);
</script>

<InspectorField label="Icon size">
  {#snippet children(ids)}
    <div class="size-row">
      <input
        type="range"
        class="size-range"
        class:mixed
        min={SHIP_SIZE_MIN}
        max={SHIP_SIZE_MAX}
        step="1"
        value={position}
        aria-labelledby={ids.label}
        aria-valuetext={mixed ? "Mixed sizes" : undefined}
        style:--filled={filled}
        onpointerdown={startSliding}
        oninput={slide}
        onchange={stopSliding}
        onpointerup={stopSliding}
        onpointercancel={stopSliding}
        onblur={stopSliding}
      />
      <span class="size-value num" aria-hidden="true">{value ?? "—"}</span>
    </div>
    <div class="size-apply">
      <Button size="sm" disabled={mixed} aria-describedby="{id}-all" onclick={useForAll}>Use for all ships</Button>
      <span class="visually-hidden" id="{id}-all">Sets every ship in this plan, and new ships, to this size.</span>
    </div>
  {/snippet}
</InspectorField>

<style>
  .size-row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .size-range {
    --track: 4px;
    --thumb: 16px;
    --fill-end: calc(var(--thumb) / 2 + (100% - var(--thumb)) * var(--filled));
    flex: 1;
    min-width: 0;
    height: var(--target-min);
    margin: 0;
    padding: 0;
    border-radius: var(--radius-sm);
    background: none;
    appearance: none;
    cursor: pointer;
  }

  .size-range:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }

  .size-range::-webkit-slider-runnable-track {
    height: var(--track);
    border-radius: var(--track);
    background: linear-gradient(to right, var(--accent) var(--fill-end), var(--border-strong) var(--fill-end));
  }

  .size-range.mixed::-webkit-slider-runnable-track {
    background: var(--border-strong);
  }

  .size-range::-webkit-slider-thumb {
    box-sizing: border-box;
    width: var(--thumb);
    height: var(--thumb);
    margin-top: calc((var(--track) - var(--thumb)) / 2);
    border: 2px solid var(--accent-contrast);
    border-radius: 50%;
    background: var(--accent);
    appearance: none;
  }

  .size-range::-moz-range-track {
    height: var(--track);
    border-radius: var(--track);
    background: var(--border-strong);
  }

  .size-range::-moz-range-progress {
    height: var(--track);
    border-radius: var(--track);
    background: var(--accent);
  }

  .size-range.mixed::-moz-range-progress {
    background: none;
  }

  .size-range::-moz-range-thumb {
    box-sizing: border-box;
    width: var(--thumb);
    height: var(--thumb);
    border: 2px solid var(--accent-contrast);
    border-radius: 50%;
    background: var(--accent);
  }

  .size-value {
    flex: none;
    min-width: 2ch;
    color: var(--text);
    font-size: var(--fs-sm);
    text-align: right;
  }

  .size-apply {
    display: flex;
  }
</style>
