<svelte:options namespace="svg" />

<script lang="ts">
  import { anchorsOf, centreOf } from "../../../lib/chart/elements";
  import {
    FONT_PX,
    GROUP_TURN_REACH_PX,
    ROTATE_REACH_PX,
    handlesOf,
    rotateHandleOffset,
    shipPx,
    shipRingRadius,
    shipSizeOf,
    textWidth,
  } from "../../../lib/chart/render";
  import type { PlanElement, ShipElement } from "../../../lib/chart/types";
  import HandleDot from "./HandleDot.svelte";
  import Pinned from "./Pinned.svelte";

  interface Props {
    list: PlanElement[];
    k: number;
  }

  let { list, k }: Props = $props();

  const single = $derived(list.length === 1 ? (list[0] ?? null) : null);
  const handles = $derived(single ? handlesOf(single) : []);
  const lead = $derived(list.length > 1 ? (list.find((element): element is ShipElement => element.kind === "ship") ?? null) : null);
  const pivot = $derived(lead ? centreOf(list) : null);
  const turnReach = $derived.by(() => {
    if (!pivot) return 0;
    const [px, py] = pivot;
    const spread = Math.max(
      0,
      ...list.flatMap((element) => anchorsOf(element).map(([x, y]) => Math.hypot(x - px, y - py))),
    );
    const largestShip = Math.max(
      0,
      ...list.map((element) => (element.kind === "ship" ? shipPx(shipSizeOf(element)) : 0)),
    );
    return spread * k + largestShip / 2 + GROUP_TURN_REACH_PX;
  });
  const dotted = (element: PlanElement): boolean =>
    element.kind === "arrow" || element.kind === "route" || element.kind === "area" || element.kind === "circle";
</script>

<g class="selection" data-layer="selection">
  {#each list as element (element.id)}
    {#if element.kind === "ship"}
      <Pinned at={[element.x, element.y]} {k}><circle r={shipRingRadius(shipSizeOf(element))} class="select-ring" /></Pinned>
    {:else if element.kind === "marker"}
      <Pinned at={element.at} {k}><circle r="17" class="select-ring" /></Pinned>
    {:else if element.kind === "text"}
      {const size = $derived(FONT_PX[element.size])}
      <Pinned at={element.at} {k}>
        <rect x="-5" y={-size * 0.8} width={textWidth(element.text, size) + 10} height={size * 1.6} rx="3" class="select-ring" />
      </Pinned>
    {/if}
    {#if !single && dotted(element)}
      {#each anchorsOf(element) as point, position (position)}
        <Pinned at={point} {k}><HandleDot r={3} variant="insert" /></Pinned>
      {/each}
    {/if}
  {/each}
  {#if single?.kind === "ship"}
    {const extra = $derived(shipPx(shipSizeOf(single)) / 2 - 10)}
    {const [hx, hy] = $derived(rotateHandleOffset(single.heading, ROTATE_REACH_PX + extra))}
    {const [sx, sy] = $derived(rotateHandleOffset(single.heading, 17 + extra))}
    {const [ex, ey] = $derived(rotateHandleOffset(single.heading, 29 + extra))}
    <Pinned at={[single.x, single.y]} {k}>
      <line x1={sx} y1={sy} x2={ex} y2={ey} class="rotate-stem" />
      <HandleDot cx={hx} cy={hy} r={5} variant="rotate" handle={{ id: single.id, type: "rotate", index: 0 }} />
    </Pinned>
  {/if}
  {#if lead && pivot}
    {const [tx, ty] = $derived(rotateHandleOffset(lead.heading, turnReach))}
    <Pinned at={pivot} {k}>
      <line x1="0" y1="0" x2={tx} y2={ty} class="turn-stem" />
      <circle r="2.5" class="centre-dot" />
      <HandleDot cx={tx} cy={ty} r={5} variant="rotate" handle={{ id: lead.id, type: "turn", index: 0 }} />
    </Pinned>
  {/if}
  {#each handles as spot (`${spot.type}:${spot.index}`)}
    <Pinned at={spot.at} {k}>
      <HandleDot
        r={spot.type === "insert" ? 3.6 : 5}
        variant={spot.type === "insert" ? "insert" : spot.type === "bend" ? "bend" : "point"}
        handle={spot}
      />
    </Pinned>
  {/each}
  {#if single?.kind === "circle"}
    <Pinned at={single.c} {k}><circle r="2.5" class="centre-dot" /></Pinned>
  {/if}
</g>

<style>
  .select-ring {
    fill: none;
    stroke: var(--plan-ink);
    stroke-width: 1.4px;
    stroke-dasharray: 3 3;
    pointer-events: none;
  }

  .rotate-stem {
    stroke: var(--plan-ink);
    stroke-width: 1.25px;
    opacity: 0.7;
    pointer-events: none;
  }

  .turn-stem {
    stroke: var(--plan-ink);
    stroke-width: 1.25px;
    stroke-dasharray: 3 3;
    opacity: 0.7;
    pointer-events: none;
  }

  .centre-dot {
    fill: var(--plan-ink);
    pointer-events: none;
  }
</style>
