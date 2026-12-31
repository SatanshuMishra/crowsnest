<script lang="ts">
  import type { ColumnSort } from "../../lib/types";

  interface Props {
    column: string;
    short: string;
    name: string;
    title?: string;
    sort: ColumnSort | null;
    align?: "start" | "end";
    rowspan?: number;
    marked?: boolean;
    onsort: (column: string) => void;
  }

  let {
    column,
    short,
    name,
    title = name,
    sort,
    align = "end",
    rowspan = 1,
    marked = false,
    onsort,
  }: Props = $props();

  const direction = $derived(sort?.column === column ? (sort.descending ? "descending" : "ascending") : undefined);
</script>

<th scope="col" {rowspan} class={["head", align, { marked }]} aria-sort={direction}>
  <button type="button" {title} onclick={() => onsort(column)}>
    <span class="label">
      {#if short === name}
        {name}
      {:else}
        <span aria-hidden="true">{short}</span><span class="visually-hidden">{name}</span>
      {/if}
    </span>
    {#if marked}<span class="visually-hidden">, sets the row highlight</span>{/if}
    {#if direction}
      <svg class="arrow" viewBox="0 0 8 8" width="8" height="8" aria-hidden="true" focusable="false">
        <path d="M4 7V1.5M1.5 4 4 1.5 6.5 4" />
      </svg>
    {/if}
  </button>
</th>

<style>
  .head {
    padding: 0;
    border-bottom: 1px solid var(--border-strong);
    background: var(--table-surface, var(--bg));
    color: var(--text-muted);
    font-size: var(--fs-xs);
    font-weight: var(--weight-regular);
    vertical-align: bottom;
    white-space: nowrap;
  }

  button {
    position: relative;
    display: flex;
    align-items: flex-end;
    width: 100%;
    min-height: var(--target-min);
    padding: var(--space-1) var(--cell-pad) var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: inherit;
    font-size: inherit;
    cursor: pointer;
    transition: color var(--duration-fast) var(--ease-out);
  }

  button:focus-visible {
    outline-offset: -2px;
  }

  .end button {
    justify-content: flex-end;
  }

  .label {
    position: relative;
  }

  button:hover,
  .head[aria-sort] button {
    color: var(--text);
  }

  .marked {
    color: var(--text);
    font-weight: var(--weight-strong);
    box-shadow: inset 0 -2px 0 var(--text);
  }

  .arrow {
    flex: none;
    margin: 0 0 0.3em 3px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
    transition: rotate var(--duration-base) var(--ease-out);
  }

  .end .arrow {
    order: -1;
    margin: 0 3px 0.3em 0;
  }

  .head[aria-sort="descending"] .arrow {
    rotate: 180deg;
  }
</style>
