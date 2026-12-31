<svelte:options namespace="svg" />

<script lang="ts">
  import { colorVar, DASHES, pointsAttr } from "../../../lib/chart/render";
  import type { AreaElement } from "../../../lib/chart/types";

  interface Props {
    element: AreaElement;
    hover: boolean;
  }

  let { element, hover }: Props = $props();

  const points = $derived(pointsAttr(element.points));
  const tone = $derived(colorVar(element.color));
  const pattern = $derived(element.dash === "solid" ? undefined : DASHES[element.dash] || DASHES.dashed);
</script>

<g data-id={element.id} class={["el area", { hover }]}>
  <polygon {points} fill={tone} fill-opacity="0.16" />
  <polygon
    {points}
    fill="none"
    stroke={tone}
    stroke-width="1.6"
    stroke-dasharray={pattern}
    stroke-linejoin="round"
    vector-effect="non-scaling-stroke"
  />
  <polygon {points} class="hit-stroke" vector-effect="non-scaling-stroke" />
</g>
