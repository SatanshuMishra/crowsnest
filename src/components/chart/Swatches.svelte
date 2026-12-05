<script lang="ts" generics="K extends ColorKey">
  import type { ColorKey } from "../../lib/chart/types";
  import { COLOR_NAMES, colorVar } from "../../lib/chart/panels";
  import { steppedIndex } from "../../lib/chart/roving";

  interface Props {
    keys: readonly K[];
    value: K | null;
    onchange: (key: K) => void;
    label?: string;
  }

  let { keys, value, onchange, label = "Colour" }: Props = $props();

  const stop = $derived(Math.max(0, keys.findIndex((key) => key === value)));

  function onkeydown(event: KeyboardEvent & { currentTarget: EventTarget & HTMLDivElement }) {
    const next = steppedIndex(event.key, stop, keys.length, "both");
    const key = next === null ? undefined : keys[next];
    if (next === null || key === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    onchange(key);
    event.currentTarget.querySelectorAll<HTMLButtonElement>("[role=radio]")[next]?.focus();
  }
</script>

<div class="swatches" role="radiogroup" aria-label={label} tabindex="-1" {onkeydown}>
  {#each keys as key, index (key)}
    <button
      type="button"
      role="radio"
      class="swatch"
      aria-checked={key === value}
      aria-label={COLOR_NAMES[key]}
      title={COLOR_NAMES[key]}
      tabindex={index === stop ? 0 : -1}
      style:--swatch={colorVar(key)}
      onclick={() => onchange(key)}
    ></button>
  {/each}
</div>

<style>
  .swatches {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 2px;
  }

  .swatch {
    position: relative;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: none;
    cursor: pointer;
  }

  .swatch::before {
    position: absolute;
    inset: 6px;
    border-radius: 50%;
    background: var(--swatch);
    box-shadow: 0 0 0 1px var(--border-strong) inset;
    content: "";
  }

  .swatch:hover {
    background: var(--surface-hover);
  }

  .swatch[aria-checked="true"] {
    box-shadow: 0 0 0 1.5px var(--text) inset;
  }
</style>
