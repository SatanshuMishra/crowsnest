<svelte:options namespace="svg" />

<script lang="ts">
  import { labelSpotBelow, polylinePath, shipPx } from "../../../lib/chart/render";
  import type { DraftModel } from "../../../lib/chart/tools.svelte";
  import HullMark from "../HullMark.svelte";
  import BoardLabel from "./BoardLabel.svelte";
  import HandleDot from "./HandleDot.svelte";
  import InkPath from "./InkPath.svelte";
  import LabelText from "./LabelText.svelte";
  import Pinned from "./Pinned.svelte";
  import RulerMark from "./RulerMark.svelte";

  interface Props {
    draft: DraftModel;
    k: number;
  }

  let { draft, k }: Props = $props();

  const segment = $derived(draft.segment ? polylinePath(draft.segment) : "");
  const path = $derived(draft.path ? polylinePath(draft.path.points, draft.path.closed) : "");
  const bend = $derived(
    draft.bend
      ? `M${draft.bend.a[0]} ${draft.bend.a[1]}Q${draft.bend.control[0]} ${draft.bend.control[1]} ${draft.bend.b[0]} ${draft.bend.b[1]}`
      : "",
  );
</script>

{#snippet line(d: string)}
  <path {d} class="halo-line" stroke-width="4" vector-effect="non-scaling-stroke" />
  <path {d} class="draft-line" vector-effect="non-scaling-stroke" />
{/snippet}

<g class="draft" data-layer="draft" pointer-events="none">
  {#if draft.marquee}
    <rect
      x={draft.marquee.x}
      y={draft.marquee.y}
      width={draft.marquee.w}
      height={draft.marquee.h}
      class="marquee"
      vector-effect="non-scaling-stroke"
    />
  {/if}
  {#if segment}
    {@render line(segment)}
  {/if}
  {#if draft.circle}
    {const [cx, cy] = $derived(draft.circle.c)}
    <circle {cx} {cy} r={draft.circle.r} class="draft-line" vector-effect="non-scaling-stroke" />
    <BoardLabel at={[cx, cy - draft.circle.r]} {k} text="{draft.circle.r.toFixed(2)} km" size={11} dy={-6} measure />
  {/if}
  {#if draft.ruler}
    <RulerMark ruler={draft.ruler} {k} />
  {/if}
  {#if bend}
    {@render line(bend)}
  {/if}
  {#if path}
    {@render line(path)}
  {/if}
  {#each draft.turns as turn, position (position)}
    <Pinned at={turn} {k}><HandleDot r={3.5} /></Pinned>
  {/each}
  {#if draft.ink}
    <InkPath d={draft.ink.d} color={draft.ink.color} width={draft.ink.width} />
  {/if}
  {#if draft.ghost}
    <Pinned at={draft.ghost.at} {k}>
      <g class="ghost">
        <g transform="rotate({draft.ghost.heading})">
          <HullMark cls={draft.ghost.cls} side={draft.ghost.side} size={shipPx(draft.ghost.size)} />
        </g>
        {#if draft.ghost.name}
          <LabelText text={draft.ghost.name} size={11.5} y={labelSpotBelow(shipPx(draft.ghost.size) / 2).y + 3} />
        {/if}
      </g>
    </Pinned>
  {/if}
  {#if draft.eraser}
    <Pinned at={draft.eraser} {k}><circle r="9" class="eraser-ring" /></Pinned>
  {/if}
  {#if draft.markerRing}
    <Pinned at={draft.markerRing} {k}><circle r="13" class="snap-ring" opacity="0.6" /></Pinned>
  {/if}
  {#if draft.snap}
    <Pinned at={draft.snap} {k}><circle r="15" class="snap-ring" /></Pinned>
  {/if}
</g>

<style>
  .draft-line {
    fill: none;
    stroke: var(--plan-ink);
    stroke-width: 1.5px;
    stroke-dasharray: 4 4;
  }

  .marquee {
    fill: color-mix(in srgb, var(--plan-ink) 8%, transparent);
    stroke: var(--plan-ink);
    stroke-width: 1px;
    stroke-dasharray: 4 3;
  }

  .ghost {
    opacity: 0.62;
  }

  .snap-ring {
    fill: none;
    stroke: var(--plan-ink);
    stroke-width: 1.5px;
  }

  .eraser-ring {
    fill: var(--board-eraser);
    stroke: var(--plan-ink);
    stroke-width: 1.25px;
  }
</style>
