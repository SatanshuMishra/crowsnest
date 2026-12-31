<svelte:options namespace="svg" />

<script lang="ts">
  import { sideOfTeam } from "../../../lib/chart/catalog.svelte";
  import { capCaption, capTone } from "../../../lib/chart/render";
  import type { ChartCap, Team } from "../../../lib/chart/types";
  import Pinned from "./Pinned.svelte";

  interface Props {
    caps: ChartCap[];
    team: Team;
    k: number;
  }

  let { caps, team, k }: Props = $props();
</script>

<g pointer-events="none">
  {#each caps as cap, index (index)}
    {const side = $derived(sideOfTeam(cap.team, team))}
    <g class="cap" style:--cap={capTone(side)}>
      <circle cx={cap.x} cy={cap.y} r={cap.r} class="cap-zone" vector-effect="non-scaling-stroke" />
      <Pinned at={[cap.x, cap.y]} {k}>
        {#if cap.base}
          <rect x="-10" y="-10" width="20" height="20" rx="3" class="cap-badge" />
          <text y="27" font-size="11" text-anchor="middle" class="cap-name">{capCaption(true, cap.letter, side)}</text>
        {:else}
          <circle r="11" class="cap-badge" />
          <text y="4.6" font-size="13" text-anchor="middle" class="cap-letter">{cap.letter}</text>
        {/if}
      </Pinned>
    </g>
  {/each}
</g>

<style>
  .cap-zone {
    fill: color-mix(in srgb, var(--cap) 9%, transparent);
    stroke: var(--cap);
    stroke-width: 1.5px;
    stroke-dasharray: 7 5;
  }

  .cap-badge {
    fill: var(--plan-halo);
    stroke: var(--cap);
    stroke-width: 1.5px;
  }

  .cap-letter {
    fill: var(--cap);
    font-family: var(--font-display);
    font-weight: var(--weight-strong);
  }

  .cap-name {
    fill: var(--cap);
    font-family: var(--font-ui);
    font-weight: var(--weight-strong);
    paint-order: stroke;
    stroke: var(--plan-halo);
    stroke-width: 3px;
    stroke-linejoin: round;
  }
</style>
