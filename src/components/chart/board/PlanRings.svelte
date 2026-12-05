<svelte:options namespace="svg" />

<script lang="ts">
  import type { CatalogIndex } from "../../../lib/chart/catalog.svelte";
  import { colorVar, shipRings } from "../../../lib/chart/render";
  import type { ShipElement } from "../../../lib/chart/types";
  import BoardLabel from "./BoardLabel.svelte";

  interface Props {
    ship: ShipElement;
    index: CatalogIndex;
    k: number;
    labelled: boolean;
  }

  let { ship, index, k, labelled }: Props = $props();

  const rings = $derived(shipRings(ship, index));
  const tone = $derived(colorVar(ship.side));
</script>

{#each rings as ring (ring.id)}
  <g class="range" data-kind={ring.id}>
    {#if ring.fill}
      <circle cx={ship.x} cy={ship.y} r={ring.r} fill={tone} fill-opacity={ring.fill} />
    {/if}
    <circle cx={ship.x} cy={ship.y} r={ring.r} fill="none" class="halo-line" stroke-width="3.4" vector-effect="non-scaling-stroke" />
    <circle
      cx={ship.x}
      cy={ship.y}
      r={ring.r}
      fill="none"
      stroke={tone}
      stroke-width={ring.width}
      stroke-opacity="0.95"
      stroke-dasharray={ring.dash}
      vector-effect="non-scaling-stroke"
    />
    {#if labelled}
      <BoardLabel at={ring.labelAt} {k} text={ring.label} size={10.5} dy={-4} {tone} />
    {/if}
  </g>
{/each}
