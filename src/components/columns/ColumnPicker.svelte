<script lang="ts">
  import CheckMark from "./CheckMark.svelte";
  import {
    MIN_COLUMNS,
    SCOPES,
    STAT_FAMILIES,
    columnFor,
    columnId,
    offers,
    scopeLabel,
    plainStatName,
    statNotice,
    toggleColumn,
    type ColumnId,
  } from "../../lib/columns";
  import type { ColumnHelpTip } from "../../lib/columnHelp.svelte";

  interface Props {
    columns: string[];
    full: boolean;
    tip: ColumnHelpTip;
    onchange: (columns: string[]) => void;
    onrefused: () => void;
  }

  let { columns, full, tip, onchange, onrefused }: Props = $props();

  const chosen = $derived(new Set(columns));
  const last = $derived(columns.length <= MIN_COLUMNS);

  function locked(id: ColumnId): boolean {
    return chosen.has(id) ? last : full;
  }

  function reason(id: ColumnId): string {
    const name = columnFor(id)?.name ?? "";
    if (!locked(id)) {
      return name;
    }
    return chosen.has(id) ? `${name}: keep at least one column` : `${name}: clear another column first`;
  }

  function toggle(event: MouseEvent, id: ColumnId) {
    if (locked(id)) {
      event.preventDefault();
      onrefused();
      return;
    }
    onchange(toggleColumn(columns, id));
  }
</script>

<table>
  <caption class="visually-hidden">Statistics to show as columns</caption>
  <thead>
    <tr>
      <th scope="col"><span class="visually-hidden">Statistic</span></th>
      {#each SCOPES as scope (scope)}
        <th scope="col" class="scope" {@attach tip.explains({ type: "scope", scope })}>{scopeLabel(scope)}</th>
      {/each}
    </tr>
  </thead>
  {#each STAT_FAMILIES as family (family.title)}
    <tbody>
      <tr class="family">
        <th scope="rowgroup" colspan={SCOPES.length + 1}>{family.title}</th>
      </tr>
      {#each family.kinds as kind (kind)}
        {const notice = $derived(statNotice(kind))}
        <tr class="stat" {@attach tip.explains({ type: "stat", kind })}>
          <th scope="row">
            {plainStatName(kind)}
            {#if notice}<span class="notice">{notice}</span>{/if}
          </th>
          {#each SCOPES as scope (scope)}
            {const id = $derived(columnId(scope, kind))}
            <td>
              {#if offers(scope, kind)}
                <label class={{ locked: locked(id) }}>
                  <CheckMark
                    checked={chosen.has(id)}
                    locked={locked(id)}
                    label={reason(id)}
                    describedBy={tip.describes({ type: "stat", kind })}
                    onclick={(event) => toggle(event, id)}
                  />
                </label>
              {/if}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  {/each}
</table>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
  }

  thead {
    position: sticky;
    top: var(--picker-top, 0px);
    z-index: 1;
  }

  thead th {
    padding: var(--space-2) 0;
    background: var(--table-surface, var(--bg));
    box-shadow: inset 0 -1px 0 var(--border-strong);
    color: var(--text-muted);
    font-size: var(--fs-xs);
    font-weight: var(--weight-regular);
    white-space: nowrap;
  }

  .scope {
    width: calc(clamp(3.6rem, 5vw, 4rem) * var(--text-scale));
    text-align: center;
  }

  .family th {
    padding: var(--space-4) 0 var(--space-1);
    border-bottom: 1px solid var(--border);
    color: var(--text-muted);
    font-size: var(--fs-sm);
    font-weight: var(--weight-medium);
    text-align: left;
  }

  .stat th {
    padding: var(--space-1) var(--space-2) var(--space-1) 0;
    font-size: var(--fs-md);
    font-weight: var(--weight-regular);
    text-align: left;
  }

  .stat > * {
    border-bottom: 1px solid var(--border);
    transition: background-color var(--duration-fast) var(--ease-out);
  }

  .stat:hover > * {
    background: var(--surface-hover);
  }

  .notice {
    display: block;
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  td {
    padding: 0;
    text-align: center;
  }

  label {
    display: grid;
    place-items: center;
    min-height: 32px;
    cursor: pointer;
  }

  .locked {
    cursor: not-allowed;
  }
</style>
