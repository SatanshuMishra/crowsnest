<svelte:options namespace="svg" />

<script lang="ts">
  import { dashOf, HALO_SPREAD } from "../../../lib/chart/render";
  import type { DashKey } from "../../../lib/chart/types";

  interface Props {
    d: string;
    tone: string;
    width: number;
    dash: DashKey;
  }

  let { d, tone, width, dash }: Props = $props();

  const pattern = $derived(dashOf(dash));
</script>

<path {d} class="halo-line" stroke-width={width + HALO_SPREAD} stroke-dasharray={pattern} vector-effect="non-scaling-stroke" />
<path
  {d}
  fill="none"
  stroke={tone}
  stroke-width={width}
  stroke-dasharray={pattern}
  stroke-linecap="round"
  stroke-linejoin="round"
  vector-effect="non-scaling-stroke"
/>
