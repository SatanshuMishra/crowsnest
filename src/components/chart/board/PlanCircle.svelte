<svelte:options namespace="svg" />

<script lang="ts">
  import { formatKm } from "../../../lib/chart/geometry";
  import { colorVar, dashOf, HALO_SPREAD } from "../../../lib/chart/render";
  import type { CircleElement } from "../../../lib/chart/types";
  import BoardLabel from "./BoardLabel.svelte";

  interface Props {
    element: CircleElement;
    k: number;
    labelled: boolean;
    hover: boolean;
  }

  let { element, k, labelled, hover }: Props = $props();

  const tone = $derived(colorVar(element.color));
  const pattern = $derived(dashOf(element.dash));
  const [cx, cy] = $derived(element.c);
</script>

<g data-id={element.id} class={["el circle", { hover }]}>
  <circle {cx} {cy} r={element.r} fill={tone} fill-opacity="0.07" stroke="none" />
  <circle
    {cx}
    {cy}
    r={element.r}
    class="halo-line"
    stroke-width={element.width + HALO_SPREAD}
    stroke-dasharray={pattern}
    vector-effect="non-scaling-stroke"
  />
  <circle
    {cx}
    {cy}
    r={element.r}
    fill="none"
    stroke={tone}
    stroke-width={element.width}
    stroke-linecap="round"
    stroke-dasharray={pattern}
    vector-effect="non-scaling-stroke"
  />
  <circle {cx} {cy} r={element.r} class="hit-stroke" vector-effect="non-scaling-stroke" />
  {#if labelled}
    <BoardLabel at={[cx, cy - element.r]} {k} text={formatKm(element.r)} size={11} dy={-6} measure />
  {/if}
</g>
