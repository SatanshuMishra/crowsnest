<svelte:options namespace="svg" />

<script lang="ts">
  import { shipHitRadius, shipPx, shipSizeOf, type LabelSpot, type ShipPose } from "../../../lib/chart/render";
  import type { ShipElement } from "../../../lib/chart/types";
  import HullMark from "../HullMark.svelte";
  import LabelText from "./LabelText.svelte";
  import Pinned from "./Pinned.svelte";

  interface Props {
    ship: ShipElement;
    pose: ShipPose | null;
    k: number;
    caption: string;
    spot: LabelSpot | null;
    hover: boolean;
  }

  let { ship, pose, k, caption, spot, hover }: Props = $props();

  const at = $derived(pose ?? ship);
  const size = $derived(shipSizeOf(ship));
</script>

<g data-id={ship.id} class={["el ship", { hover }]} data-side={ship.side}>
  {#if caption}
    <title>{caption}</title>
  {/if}
  <Pinned at={[at.x, at.y]} {k}>
    <circle r={shipHitRadius(size)} class="hit-fill-box" />
    <g transform="rotate({at.heading})">
      <HullMark cls={ship.cls} side={ship.side} size={shipPx(size)} state={ship.state} />
    </g>
    {#if caption && spot}
      <LabelText text={caption} size={11.5} x={spot.x} y={spot.y} anchor={spot.anchor} />
    {/if}
  </Pinned>
</g>

<style>
  .hover .hit-fill-box {
    fill: color-mix(in srgb, var(--plan-ink) 14%, transparent);
  }
</style>
