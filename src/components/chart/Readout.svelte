<script lang="ts">
  import { board } from "../../lib/chart/board.svelte";
  import { readout } from "../../lib/chart/panels";
  import { chart } from "../../lib/chart/store.svelte";

  const map = $derived(chart.currentMap);
  const point = $derived(board.pointer);
  const reading = $derived(map && point ? readout(map, point) : null);
</script>

{#if reading}
  <div class="readout">
    {#if reading.square}
      <b>{reading.square}</b>
    {:else}
      <span>Outside the battle area</span>
    {/if}
    <span class="num">{reading.coords}</span>
  </div>
{/if}

<style>
  .readout {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: max-content;
    height: 34px;
    padding: 0 var(--space-3);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--glass);
    box-shadow: var(--shadow-pop);
    color: var(--text-muted);
    font-size: var(--fs-xs);
    pointer-events: none;
    backdrop-filter: blur(14px) saturate(1.2);
  }

  b {
    color: var(--text);
    font-weight: var(--weight-strong);
  }
</style>
