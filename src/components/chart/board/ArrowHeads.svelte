<svelte:options namespace="svg" />

<script lang="ts">
  import { HALO_SPREAD } from "../../../lib/chart/render";

  interface Props {
    heads: string[];
    tone: string;
    width: number;
  }

  let { heads, tone, width }: Props = $props();
</script>

{#each heads as points, index (index)}
  <polyline {points} class="halo-line" stroke-width={width + HALO_SPREAD} vector-effect="non-scaling-stroke" />
  <polyline
    {points}
    fill="none"
    stroke={tone}
    stroke-width={width}
    stroke-linecap="round"
    stroke-linejoin="round"
    vector-effect="non-scaling-stroke"
  />
{/each}
