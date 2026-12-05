<svelte:options namespace="svg" />

<script lang="ts">
  import { playableOrigin } from "../../../lib/chart/geometry";
  import { outsidePath } from "../../../lib/chart/render";
  import type { ChartMap } from "../../../lib/chart/types";

  interface Props {
    map: ChartMap;
  }

  let { map }: Props = $props();

  const outside = $derived(outsidePath(map));
  const origin = $derived(playableOrigin(map));
</script>

<g pointer-events="none">
  {#if outside}
    <path class="outside" fill-rule="evenodd" d={outside} />
  {/if}
  <rect class="playable" x={origin} y={origin} width={map.km} height={map.km} vector-effect="non-scaling-stroke" />
</g>

<style>
  .outside {
    fill: var(--board-outside);
  }

  .playable {
    fill: none;
    stroke: var(--board-frame);
    stroke-width: 1px;
  }
</style>
