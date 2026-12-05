<svelte:options namespace="svg" />

<script lang="ts">
  import { gridLabels, gridPath } from "../../../lib/chart/render";
  import type { ChartMap } from "../../../lib/chart/types";
  import Pinned from "./Pinned.svelte";

  interface Props {
    map: ChartMap;
    k: number;
  }

  let { map, k }: Props = $props();

  const lines = $derived(gridPath(map));
  const labels = $derived(gridLabels(map));
</script>

<g pointer-events="none">
  <path class="grid-lines" d={lines} vector-effect="non-scaling-stroke" />
  <g class="grid-labels">
    {#each labels.columns as label (label.text)}
      <Pinned at={label.at} {k}>
        <text y="14" font-size="11" text-anchor="middle">{label.text}</text>
      </Pinned>
    {/each}
    {#each labels.rows as label (label.text)}
      <Pinned at={label.at} {k}>
        <text x="7" y="4" font-size="11">{label.text}</text>
      </Pinned>
    {/each}
  </g>
</g>

<style>
  .grid-lines {
    fill: none;
    stroke: var(--board-grid);
    stroke-width: 1px;
  }

  .grid-labels text {
    fill: var(--board-grid-label);
    font-family: var(--font-ui);
    font-weight: var(--weight-medium);
    paint-order: stroke;
    stroke: var(--board-grid-halo);
    stroke-width: 2.5px;
  }
</style>
