<svelte:options namespace="svg" />

<script lang="ts">
  import type { RadialItem } from "../../lib/chart/ui-types";
  import ChartIcon from "./ChartIcon.svelte";
  import ClassGlyph from "./ClassGlyph.svelte";

  interface Props {
    item: RadialItem;
  }

  let { item }: Props = $props();

  const POINTER = "M0 -9 4.5 7 0 4 -4.5 7Z";
</script>

{#if item.swatch}
  <circle r="8.5" fill={item.swatch} stroke="var(--plan-halo)" stroke-width="1.5" />
{:else if item.glyph}
  <g transform="translate(-10 -10)">
    <ClassGlyph cls={item.glyph.cls} side={item.glyph.side} size={20} />
  </g>
{:else if item.bearing !== undefined}
  <g transform="scale({22 / 24}) rotate({item.bearing})">
    <path d={POINTER} fill="currentColor" />
  </g>
{:else}
  <g class="icon-slot" transform="translate(-10 -10)">
    <ChartIcon name={item.icon ?? "more"} size={20} />
  </g>
{/if}

<style>
  .icon-slot :global(svg) {
    stroke-width: 2.1;
  }
</style>
