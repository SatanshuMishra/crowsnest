<svelte:options namespace="svg" />

<script lang="ts">
  import { HULLS } from "../../lib/chart/hulls";
  import type { ShipClass, Side } from "../../lib/chart/types";

  interface Props {
    cls: ShipClass;
    side: Side;
    size?: number;
    state?: "active" | "unspotted";
  }

  let { cls, side, size = 22, state = "active" }: Props = $props();

  const hull = $derived(HULLS[cls] ?? HULLS.dd);
  const color = $derived(side === "enemy" ? "var(--plan-enemy)" : "var(--plan-ally)");
  const unspotted = $derived(state === "unspotted");
</script>

<g transform="scale({size / 24})">
  <path
    d={hull.outline}
    fill="var(--plan-halo)"
    stroke="var(--plan-halo)"
    stroke-width="1.6"
    stroke-linejoin="round"
    opacity={unspotted ? 0.55 : undefined}
  />
  {#each hull.pieces as piece (piece)}
    {#if unspotted}
      <path d={piece} fill="none" stroke={color} stroke-width="0.9" stroke-linejoin="round" />
    {:else}
      <path d={piece} fill={color} stroke={color} stroke-width="0.35" stroke-linejoin="round" />
    {/if}
  {/each}
</g>
