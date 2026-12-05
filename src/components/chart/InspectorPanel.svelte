<script lang="ts">
  import { chart } from "../../lib/chart/store.svelte";
  import DrawingInspector from "./DrawingInspector.svelte";
  import PageInspector from "./PageInspector.svelte";
  import SelectionInspector from "./SelectionInspector.svelte";
  import ShipInspector from "./ShipInspector.svelte";

  const selected = $derived(chart.selected);
  const single = $derived(selected.length === 1 ? selected[0] : undefined);
  const page = $derived(chart.page);
  const plan = $derived(chart.plan);
</script>

<div class="inspector-panel">
  {#if selected.length > 1}
    <SelectionInspector list={selected} />
  {:else if single?.kind === "ship"}
    {#key single.id}
      <ShipInspector ship={single} />
    {/key}
  {:else if single}
    {#key single.id}
      <DrawingInspector element={single} />
    {/key}
  {:else if page && plan}
    {#key page.id}
      <PageInspector {page} {plan} />
    {/key}
  {:else}
    <p class="inspector-tip">Open or start a plan, then select something on the map to edit it here.</p>
  {/if}
</div>

<style>
  .inspector-panel {
    height: 100%;
    min-width: 0;
    overflow: hidden auto;
    background: var(--bg);
  }

  .inspector-panel :global(.inspector-head) {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  .inspector-panel :global(.kind-icon) {
    display: grid;
    flex: none;
    place-items: center;
    width: 28px;
    height: 28px;
    color: var(--text-muted);
    font-weight: var(--weight-strong);
  }

  .inspector-panel :global(.inspector-title) {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: var(--weight-strong);
    letter-spacing: var(--tracking-display);
    overflow-wrap: anywhere;
  }

  .inspector-panel :global(.inspector-meta) {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .inspector-panel :global(.inspector-section) {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  .inspector-panel :global(.section-label) {
    margin: 0 0 calc(var(--space-1) * -1);
    color: var(--text-muted);
    font-size: var(--fs-xs);
    font-weight: var(--weight-medium);
  }

  .inspector-panel :global(.actions-row) {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .inspector-panel :global(.heading-row),
  .inspector-panel :global(.turn-row) {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  .inspector-panel :global(.heading-row .text-input) {
    width: 5.5rem;
  }

  .inspector-panel :global(.unit) {
    margin-right: var(--space-2);
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .inspector-panel :global(.text-input) {
    width: 100%;
    min-height: 30px;
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font-size: var(--fs-sm);
  }

  .inspector-panel :global(textarea.text-input) {
    padding: var(--space-2);
    line-height: 1.4;
    resize: vertical;
  }

  .inspector-panel :global(.text-input.narrow) {
    width: 6rem;
  }

  .inspector-panel :global(.text-input.mini) {
    flex: none;
    width: auto;
    min-height: 26px;
    font-size: var(--fs-xs);
  }

  .inspector-panel :global(.text-input:focus) {
    border-color: transparent;
    outline: 2px solid var(--focus);
    outline-offset: -1px;
  }

  .inspector-panel :global(.text-input[aria-invalid="true"]) {
    border-color: var(--danger);
  }

  .inspector-panel :global(.field-button) {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    min-height: 30px;
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }

  .inspector-panel :global(.field-button > span) {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .inspector-panel :global(.field-button > svg) {
    color: var(--text-muted);
  }

  .inspector-panel :global(.field-button:hover) {
    background: var(--surface-hover);
  }

  .inspector-panel :global(.range-list),
  .inspector-panel :global(.fleet-list) {
    display: grid;
    gap: 0;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .inspector-panel :global(.range-row) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    min-height: 30px;
    border-bottom: 1px solid var(--border);
  }

  .inspector-panel :global(.range-row:last-child) {
    border-bottom: 0;
  }

  .inspector-panel :global(.range-value) {
    flex: none;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .inspector-panel :global(.facts) {
    display: grid;
    gap: 0;
    margin: 0;
  }

  .inspector-panel :global(.facts > div) {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-1) 0;
    border-bottom: 1px solid var(--border);
    font-size: var(--fs-sm);
  }

  .inspector-panel :global(.facts > div:last-child) {
    border-bottom: 0;
  }

  .inspector-panel :global(.facts dt) {
    color: var(--text-muted);
  }

  .inspector-panel :global(.facts dd) {
    margin: 0;
    text-align: right;
  }

  .inspector-panel :global(.fleet-row) {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: calc(100% + var(--space-4));
    min-height: 30px;
    margin: 0 calc(var(--space-2) * -1);
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text);
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }

  .inspector-panel :global(.fleet-row:hover) {
    background: var(--surface-hover);
  }

  .inspector-panel :global(.fleet-name) {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .inspector-panel :global(.fleet-meta) {
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  .inspector-panel :global(.muted-line) {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .inspector-tip,
  .inspector-panel :global(.inspector-tip) {
    margin: 0;
    padding: var(--space-4);
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }
</style>
