<svelte:options namespace="svg" />

<script lang="ts">
  import { handleKey, type HandleRef } from "../../../lib/chart/render";

  type Variant = "point" | "insert" | "bend" | "rotate";

  interface Props {
    r: number;
    variant?: Variant;
    handle?: HandleRef | null;
    cx?: number;
    cy?: number;
  }

  let { r, variant = "point", handle = null, cx = 0, cy = 0 }: Props = $props();
</script>

<circle
  {cx}
  {cy}
  {r}
  class="handle"
  class:insert={variant === "insert"}
  class:bend={variant === "bend"}
  class:rotate={variant === "rotate"}
  class:grabbable={handle !== null}
  data-handle={handle ? handleKey(handle) : undefined}
/>

<style>
  .handle {
    fill: var(--plan-ink);
    stroke: var(--plan-halo);
    stroke-width: 2px;
  }

  .bend,
  .rotate {
    fill: var(--plan-halo);
    stroke: var(--plan-ink);
    stroke-width: 1.75px;
  }

  .insert {
    fill: var(--plan-halo);
    stroke: var(--plan-ink);
    stroke-width: 1.25px;
    opacity: 0.9;
  }

  .grabbable {
    cursor: grab;
  }

  .grabbable.rotate {
    cursor: alias;
  }
</style>
