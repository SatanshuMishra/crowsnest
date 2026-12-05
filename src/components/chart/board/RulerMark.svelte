<svelte:options namespace="svg" />

<script lang="ts">
  import { rulerReadout, type Ruler } from "../../../lib/chart/render";
  import Pinned from "./Pinned.svelte";

  interface Props {
    ruler: Ruler;
    k: number;
  }

  let { ruler, k }: Props = $props();

  const readout = $derived(rulerReadout(ruler));
</script>

<g class="ruler">
  <line x1={ruler.a[0]} y1={ruler.a[1]} x2={ruler.b[0]} y2={ruler.b[1]} class="ruler-halo" vector-effect="non-scaling-stroke" />
  <line x1={ruler.a[0]} y1={ruler.a[1]} x2={ruler.b[0]} y2={ruler.b[1]} class="ruler-line" vector-effect="non-scaling-stroke" />
  <Pinned at={ruler.a} {k}><circle r="4" class="ruler-end" /></Pinned>
  <Pinned at={ruler.b} {k}><circle r="4" class="ruler-end" /></Pinned>
  <Pinned at={readout.mid} {k}>
    <g class="ruler-tag">
      <rect x="-58" y="-36" width="116" height="34" rx="6" />
      <text y="-20" text-anchor="middle" class="ruler-km">{readout.distance}</text>
      <text y="-7" text-anchor="middle" class="ruler-sub">{readout.detail}</text>
    </g>
  </Pinned>
</g>

<style>
  .ruler-line {
    stroke: var(--plan-ink);
    stroke-width: 1.5px;
    stroke-dasharray: 6 4;
  }

  .ruler-halo {
    stroke: var(--plan-halo);
    stroke-width: 4.5px;
  }

  .ruler-end {
    fill: var(--plan-ink);
    stroke: var(--plan-halo);
    stroke-width: 2px;
  }

  .ruler-tag rect {
    fill: var(--plan-halo);
    stroke: var(--board-tag-edge);
    stroke-width: 1px;
  }

  .ruler-km {
    fill: var(--plan-ink);
    font-family: var(--font-ui);
    font-size: 13px;
    font-weight: var(--weight-strong);
    font-variant-numeric: tabular-nums;
  }

  .ruler-sub {
    fill: var(--board-tag-detail);
    font-family: var(--font-ui);
    font-size: 10.5px;
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
  }
</style>
