<svelte:options namespace="svg" />

<script lang="ts">
  import { arrowHeads, arrowPath, arrowSamples, colorVar } from "../../../lib/chart/render";
  import type { ArrowElement } from "../../../lib/chart/types";
  import ArrowHeads from "./ArrowHeads.svelte";
  import StrokePair from "./StrokePair.svelte";

  interface Props {
    element: ArrowElement;
    k: number;
    hover: boolean;
  }

  let { element, k, hover }: Props = $props();

  const d = $derived(arrowPath(element));
  const heads = $derived(arrowHeads(arrowSamples(element), element.head, element.width, k));
  const tone = $derived(colorVar(element.color));
</script>

<g data-id={element.id} class={["el arrow", { hover }]}>
  <StrokePair {d} {tone} width={element.width} dash={element.dash} />
  <ArrowHeads {heads} {tone} width={element.width} />
  <path {d} class="hit-stroke" vector-effect="non-scaling-stroke" />
</g>
