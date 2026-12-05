<script lang="ts">
  import { gotoPage, setTool } from "../../lib/chart/actions";
  import { setPresent } from "../../lib/chart/chrome.svelte";
  import { chart } from "../../lib/chart/store.svelte";
  import Button from "../ui/Button.svelte";
  import ChartIconButton from "./ChartIconButton.svelte";
  import ToolButton from "./ToolButton.svelte";

  const plan = $derived(chart.plan);
  const page = $derived(chart.page);
  const index = $derived(plan && page ? plan.pageIds.indexOf(page.id) : -1);
  const count = $derived(plan?.pageIds.length ?? 0);
  const notes = $derived(page?.notes?.trim() ?? "");
  const tool = $derived(chart.ui.tool);
</script>

{#if plan && page}
  <div class="present-layer">
    <div class="present-top">
      <div class="glass present-title">
        <p class="present-plan">{plan.name}</p>
        <p class="present-page"><span class="num">{page.clock}</span> {page.name}</p>
      </div>
      <div class="glass present-controls" role="toolbar" aria-label="Presenting">
        <ChartIconButton icon="back" label="Previous page" hint="Page Up" unavailable={index <= 0} onclick={() => gotoPage(-1)} />
        <span class="num present-count" aria-live="polite">{index + 1} of {count}</span>
        <ChartIconButton
          icon="chevron"
          label="Next page"
          hint="Page Down"
          unavailable={index >= count - 1}
          onclick={() => gotoPage(1)}
        />
        <span class="divider" aria-hidden="true"></span>
        <ToolButton label="Select" hint="V" icon="select" active={tool === "select"} onclick={() => setTool("select")} />
        <ToolButton label="Laser pointer" hint="K" icon="laser" active={tool === "laser"} onclick={() => setTool("laser")} />
        <ToolButton label="Ink pen" hint="D" icon="ink" active={tool === "ink"} onclick={() => setTool("ink")} />
        <ToolButton label="Eraser" hint="E" icon="eraser" active={tool === "eraser"} onclick={() => setTool("eraser")} />
        <span class="divider" aria-hidden="true"></span>
        <Button variant="ghost" onclick={() => setPresent(false)}>Exit<kbd>Esc</kbd></Button>
      </div>
    </div>
    {#if notes}
      <p class="glass present-notes">{notes}</p>
    {/if}
  </div>
{/if}

<style>
  .present-layer {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    height: 100%;
    padding: var(--space-3);
    pointer-events: none;
  }

  .present-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .glass {
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--glass);
    box-shadow: var(--shadow-pop);
    pointer-events: auto;
    backdrop-filter: blur(14px) saturate(1.2);
  }

  .present-title {
    min-width: 0;
    padding: var(--space-2) var(--space-4);
  }

  .present-plan {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .present-page {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-weight: var(--weight-strong);
  }

  .present-page .num {
    margin-right: var(--space-2);
    color: var(--text-muted);
    font-weight: var(--weight-regular);
  }

  .present-controls {
    display: flex;
    flex: none;
    align-items: center;
    gap: 2px;
    padding: 4px;
  }

  .present-count {
    min-width: 4.5rem;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    text-align: center;
  }

  .divider {
    width: 1px;
    height: 20px;
    margin: 0 var(--space-1);
    background: var(--border);
  }

  kbd {
    min-width: var(--space-4);
    margin-left: var(--space-1);
    padding: 0 var(--space-1);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    font-family: var(--font-ui);
    font-size: var(--fs-xs);
    line-height: 1.5;
    text-align: center;
  }

  .present-notes {
    align-self: center;
    max-width: min(46rem, calc(100% - 30rem));
    margin: 0 0 calc(var(--space-5) - var(--space-3));
    padding: var(--space-3) var(--space-4);
    font-size: var(--fs-lg);
    line-height: 1.4;
    white-space: pre-wrap;
  }
</style>
