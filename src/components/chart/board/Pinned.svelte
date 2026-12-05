<svelte:options namespace="svg" />

<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Point } from "../../../lib/chart/types";

  interface Props {
    at: Point;
    k: number;
    rotate?: number;
    children: Snippet;
  }

  let { at, k, rotate = 0, children }: Props = $props();

  const transform = $derived(`translate(${at[0]} ${at[1]}) scale(${1 / k})${rotate ? ` rotate(${rotate})` : ""}`);
</script>

<g {transform}>{@render children()}</g>
