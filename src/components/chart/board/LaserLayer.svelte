<svelte:options namespace="svg" />

<script lang="ts">
  import { pointsAttr } from "../../../lib/chart/render";
  import type { LaserTrail } from "../../../lib/chart/tools.svelte";
  import Pinned from "./Pinned.svelte";

  interface Props {
    laser: LaserTrail;
    k: number;
  }

  let { laser, k }: Props = $props();
</script>

<g class="laser" data-layer="laser" pointer-events="none">
  {#each laser.strokes as stroke, position (position)}
    <polyline
      points={pointsAttr(stroke)}
      class="laser-trail"
      stroke-width="3.5"
      opacity={laser.fade}
      vector-effect="non-scaling-stroke"
    />
  {/each}
  {#if laser.dot}
    <Pinned at={laser.dot} {k}>
      <circle r="7" class="laser-dot" />
      <circle r="2.6" class="laser-core" />
    </Pinned>
  {/if}
</g>

<style>
  .laser-trail {
    fill: none;
    stroke: var(--laser);
    stroke-linecap: round;
    stroke-linejoin: round;
    filter: drop-shadow(0 0 5px var(--laser));
  }

  .laser-dot {
    fill: var(--laser);
    filter: drop-shadow(0 0 7px var(--laser));
  }

  .laser-core {
    fill: var(--laser-core);
  }
</style>
