<svelte:options namespace="svg" />

<script lang="ts">
  import type { LabelAnchor } from "../../../lib/chart/render";

  interface Props {
    text: string;
    size: number;
    x?: number;
    y?: number;
    anchor?: LabelAnchor;
    tone?: string | null;
    measure?: boolean;
  }

  let { text, size, x = 0, y = 0, anchor = "middle", tone = null, measure = false }: Props = $props();
</script>

<text {x} {y} font-size={size} text-anchor={anchor} class={["board-label", { measure }]} style:fill={tone ?? undefined}>{text}</text>

<style>
  .board-label {
    fill: var(--plan-ink);
    font-family: var(--font-ui);
    font-weight: var(--weight-medium);
    paint-order: stroke;
    stroke: var(--plan-halo);
    stroke-width: 3.5px;
    stroke-linejoin: round;
    pointer-events: none;
  }

  .measure {
    font-variant-numeric: tabular-nums;
  }
</style>
