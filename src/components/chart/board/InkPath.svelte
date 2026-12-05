<svelte:options namespace="svg" />

<script lang="ts">
  import { colorVar } from "../../../lib/chart/render";
  import type { InkColorKey } from "../../../lib/chart/types";

  interface Props {
    d: string;
    color: InkColorKey;
    width: number;
  }

  let { d, color, width }: Props = $props();
</script>

<path {d} class="ink-stroke" stroke={colorVar(color)} stroke-width={width} vector-effect="non-scaling-stroke" />

<style>
  .ink-stroke {
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
