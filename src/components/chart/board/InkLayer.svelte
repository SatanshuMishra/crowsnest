<svelte:options namespace="svg" />

<script lang="ts">
  import type { InkStroke } from "../../../lib/chart/types";
  import InkMark from "./InkMark.svelte";

  interface Props {
    strokes: InkStroke[];
  }

  let { strokes }: Props = $props();
</script>

<g class="ink-layer" data-layer="ink" pointer-events="none">
  {#each strokes as stroke (stroke.id)}
    <InkMark {stroke} />
  {/each}
</g>
