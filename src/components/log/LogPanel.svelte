<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    note?: string;
    children: Snippet;
  }

  let { title, note, children }: Props = $props();
  const id = $props.id();
</script>

<section aria-labelledby="{id}-title">
  <header>
    <h2 id="{id}-title">{title}</h2>
    {#if note}<p>{note}</p>{/if}
  </header>
  {@render children()}
</section>

<style>
  section {
    display: grid;
    gap: var(--space-2);
    min-width: 0;
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0 var(--space-4);
  }

  h2 {
    margin: 0;
    font-size: var(--fs-lg);
    font-weight: var(--weight-strong);
  }

  p {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  section :global(table) {
    width: 100%;
    border-collapse: collapse;
  }

  section :global(th),
  section :global(td) {
    height: var(--row-height);
    padding: 0 var(--cell-pad);
    border-bottom: 1px solid var(--border);
    font-size: var(--fs-md);
    font-weight: var(--weight-regular);
    text-align: left;
    white-space: nowrap;
  }

  section :global(thead th) {
    height: auto;
    padding-bottom: var(--space-2);
    border-bottom-color: var(--border-strong);
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  section :global(th:first-child) {
    padding-left: 0;
  }

  section :global(:is(th, td):last-child) {
    padding-right: 0;
  }

  section :global(.end) {
    text-align: right;
  }

  section :global(.quiet) {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }
</style>
