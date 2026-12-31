<svelte:options namespace="svg" />

<script lang="ts">
  import { colorVar, FONT_PX, textWidth } from "../../../lib/chart/render";
  import type { TextElement } from "../../../lib/chart/types";
  import Pinned from "./Pinned.svelte";

  interface Props {
    element: TextElement;
    k: number;
    hover: boolean;
  }

  let { element, k, hover }: Props = $props();

  const size = $derived(FONT_PX[element.size]);
  const width = $derived(textWidth(element.text, size));
</script>

<g data-id={element.id} class={["el text", { hover }]}>
  <Pinned at={element.at} {k}>
    <rect x="-4" y={-size * 0.75} width={width + 8} height={size * 1.5} class="hit-fill-box" />
    <text font-size={size} class="board-text" style:fill={colorVar(element.color)} dominant-baseline="middle">{element.text || " "}</text>
  </Pinned>
</g>

<style>
  .board-text {
    font-family: var(--font-ui);
    font-weight: var(--weight-strong);
    paint-order: stroke;
    stroke: var(--plan-halo);
    stroke-width: 4px;
    stroke-linejoin: round;
  }
</style>
