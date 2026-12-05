<script lang="ts">
  import { board, fit, zoomCentre } from "../../lib/chart/board.svelte";
  import { fitScale, niceScale, zoomPercent } from "../../lib/chart/panels";
  import { chart } from "../../lib/chart/store.svelte";
  import ChartIconButton from "./ChartIconButton.svelte";

  const ZOOM_STEP = 1.25;

  const k = $derived(board.view.k);
  const fitK = $derived(fitScale(board.width, board.height, chart.currentMap?.km ?? 0));
  const scale = $derived(niceScale(k));
  const zoom = $derived(zoomPercent(k, fitK));
</script>

<div class="zoom-hud">
  <div class="scale-bar" role="img" aria-label="Scale bar, {scale.km} km">
    <span class="scale-line" style:width="{scale.px}px"></span>
    <span class="num" aria-hidden="true">{scale.km} km</span>
  </div>
  <div class="zoom-group">
    <ChartIconButton small icon="minus" label="Zoom out" hint="−" onclick={() => zoomCentre(1 / ZOOM_STEP)} />
    <button
      type="button"
      class="zoom-value num"
      title="Fit the map  Shift+1"
      aria-label="Zoom {zoom}%, fit the map"
      onclick={() => fit()}
    >
      {zoom}%
    </button>
    <ChartIconButton small icon="plus" label="Zoom in" hint="+" onclick={() => zoomCentre(ZOOM_STEP)} />
  </div>
</div>

<style>
  .zoom-hud {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: max-content;
    padding: 2px 2px 2px var(--space-3);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--glass);
    box-shadow: var(--shadow-pop);
    backdrop-filter: blur(14px) saturate(1.2);
  }

  .scale-bar {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .scale-line {
    display: block;
    height: 6px;
    border: 1.5px solid var(--text);
    border-top: 0;
    transition: width var(--duration-fast) var(--ease-out);
  }

  .zoom-group {
    display: flex;
    align-items: center;
  }

  .zoom-value {
    min-width: 3.5rem;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text);
    font-size: var(--fs-xs);
    cursor: pointer;
  }

  .zoom-value:hover {
    background: var(--surface-hover);
  }
</style>
