<svelte:options namespace="svg" />

<script lang="ts">
  import { sampleSmooth, smoothPath } from "../../../lib/chart/geometry";
  import { arrowHeads, colorVar } from "../../../lib/chart/render";
  import type { RouteElement } from "../../../lib/chart/types";
  import ArrowHeads from "./ArrowHeads.svelte";
  import BoardLabel from "./BoardLabel.svelte";
  import StrokePair from "./StrokePair.svelte";

  interface Props {
    element: RouteElement;
    k: number;
    caption: string | null;
    hover: boolean;
  }

  let { element, k, caption, hover }: Props = $props();

  const d = $derived(smoothPath(element.points));
  const heads = $derived(arrowHeads(sampleSmooth(element.points), element.head, element.width, k));
  const tone = $derived(colorVar(element.color));
  const end = $derived(element.points.at(-1));
</script>

<g data-id={element.id} class={["el route", { hover }]}>
  <StrokePair {d} {tone} width={element.width} dash={element.dash} />
  <ArrowHeads {heads} {tone} width={element.width} />
  <path {d} class="hit-stroke" vector-effect="non-scaling-stroke" />
  {#if caption && end}
    <BoardLabel at={end} {k} text={caption} size={11} dy={-12} measure />
  {/if}
</g>
