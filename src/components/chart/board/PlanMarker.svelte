<svelte:options namespace="svg" />

<script lang="ts">
  import { colorVar, MARKER_PX } from "../../../lib/chart/render";
  import type { MarkerElement } from "../../../lib/chart/types";
  import ChartIcon from "../ChartIcon.svelte";
  import Pinned from "./Pinned.svelte";

  interface Props {
    element: MarkerElement;
    k: number;
    hover: boolean;
  }

  let { element, k, hover }: Props = $props();

  const tone = $derived(colorVar(element.color));
</script>

<g data-id={element.id} class={["el marker", { hover }]}>
  <Pinned at={element.at} {k}>
    <circle r={MARKER_PX} class="marker-disc" style:stroke={tone} />
    <g class="marker-glyph" transform="translate(-8.25 -8.25)" style:color={tone}>
      <ChartIcon name={element.icon} size={16.5} />
    </g>
  </Pinned>
</g>

<style>
  .marker-disc {
    fill: var(--plan-halo);
    stroke-width: 1.5px;
  }

  .hover .marker-disc {
    fill: color-mix(in srgb, var(--plan-ink) 20%, var(--plan-halo));
  }

  .marker-glyph :global(path) {
    stroke-width: 2.4px;
  }
</style>
