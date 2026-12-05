<svelte:options namespace="svg" />

<script lang="ts">
  import { anchorsOf } from "../../../lib/chart/elements";
  import { FONT_PX, handlesOf, rotateHandleOffset, textWidth } from "../../../lib/chart/render";
  import type { PlanElement } from "../../../lib/chart/types";
  import HandleDot from "./HandleDot.svelte";
  import Pinned from "./Pinned.svelte";

  interface Props {
    list: PlanElement[];
    k: number;
  }

  let { list, k }: Props = $props();

  const single = $derived(list.length === 1 ? (list[0] ?? null) : null);
  const handles = $derived(single ? handlesOf(single) : []);
  const dotted = (element: PlanElement): boolean =>
    element.kind === "arrow" || element.kind === "route" || element.kind === "area" || element.kind === "circle";
</script>

<g class="selection" data-layer="selection">
  {#each list as element (element.id)}
    {#if element.kind === "ship"}
      <Pinned at={[element.x, element.y]} {k}><circle r="14.5" class="select-ring" /></Pinned>
    {:else if element.kind === "marker"}
      <Pinned at={element.at} {k}><circle r="17" class="select-ring" /></Pinned>
    {:else if element.kind === "text"}
      {@const size = FONT_PX[element.size]}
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
    {@const [hx, hy] = rotateHandleOffset(single.heading)}
    {@const [sx, sy] = rotateHandleOffset(single.heading, 17)}
    {@const [ex, ey] = rotateHandleOffset(single.heading, 29)}
    <Pinned at={[single.x, single.y]} {k}>
      <line x1={sx} y1={sy} x2={ex} y2={ey} class="rotate-stem" />
      <HandleDot cx={hx} cy={hy} r={5} variant="rotate" handle={{ id: single.id, type: "rotate", index: 0 }} />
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

  .centre-dot {
    fill: var(--plan-ink);
    pointer-events: none;
  }
</style>
