<svelte:options namespace="svg" />

<script lang="ts">
  import { colorVar, onionShipPx, shipSizeOf, type OnionGhost } from "../../../lib/chart/render";
  import HullMark from "../HullMark.svelte";
  import Pinned from "./Pinned.svelte";

  interface Props {
    ghosts: OnionGhost[];
    k: number;
  }

  let { ghosts, k }: Props = $props();
</script>

<g class="onion" data-layer="onion" pointer-events="none">
  {#each ghosts as ghost (ghost.ship.id)}
    {const ship = $derived(ghost.ship)}
    {#if ghost.to}
      <line x1={ship.x} y1={ship.y} x2={ghost.to[0]} y2={ghost.to[1]} class="halo-line" stroke-width="4" vector-effect="non-scaling-stroke" />
      <line
        x1={ship.x}
        y1={ship.y}
        x2={ghost.to[0]}
        y2={ghost.to[1]}
        stroke={colorVar(ship.side)}
        stroke-width="1.6"
        stroke-dasharray="2 5"
        stroke-linecap="round"
        vector-effect="non-scaling-stroke"
      />
    {/if}
    <Pinned at={[ship.x, ship.y]} {k} rotate={ship.heading}>
      <HullMark cls={ship.cls} side={ship.side} size={onionShipPx(shipSizeOf(ship))} state="active" />
    </Pinned>
  {/each}
</g>

<style>
  .onion {
    opacity: 0.55;
  }
</style>
