<script lang="ts">
  import { tick } from "svelte";
  import Icon from "../ui/Icon.svelte";
  import { ColumnMoves } from "../../lib/columnMoves.svelte";
  import { MIN_COLUMNS, plainStatName, type StatColumn } from "../../lib/columns";

  interface Props {
    columns: string[];
    onchange: (columns: string[]) => void;
  }

  let { columns, onchange }: Props = $props();

  const moves = new ColumnMoves(
    () => columns,
    (next) => onchange(next),
  );
  const groups = $derived(moves.groups);
  let lists = $state<HTMLElement>();

  function buttonOf(event: MouseEvent): HTMLElement {
    return event.currentTarget as HTMLElement;
  }

  async function keepingFocus(button: HTMLElement, change: () => void) {
    change();
    await tick();
    button.focus();
  }

  async function remove(button: HTMLElement, column: StatColumn) {
    const row = button.closest("li");
    const neighbour = row?.nextElementSibling ?? row?.previousElementSibling;
    moves.remove(column);
    await tick();
    const next = button.isConnected ? button : (neighbour ?? lists)?.querySelector<HTMLElement>("[data-remove]");
    next?.focus();
  }
</script>

<svelte:window onpointermove={moves.carry} onpointerup={moves.drop} onpointercancel={moves.cancel} />

<p class="note">Top to bottom here is left to right in the table.</p>
<p class="visually-hidden" aria-live="polite">{moves.announcement}</p>
<div class={["groups", { dragging: moves.lifted !== null }]} bind:this={lists}>
  {#each groups as group, groupIndex (group.scope)}
    <section aria-label={group.label}>
      <header>
        <h3>{group.label}</h3>
        {#if groups.length > 1}
          <button
            type="button"
            class="tool"
            aria-label="Move {group.label} earlier"
            title="Move {group.label} earlier"
            aria-disabled={groupIndex === 0 || undefined}
            onclick={(event) => keepingFocus(buttonOf(event), () => moves.group(group, groupIndex - 1))}
          >
            <Icon name="up" />
          </button>
          <button
            type="button"
            class="tool"
            aria-label="Move {group.label} later"
            title="Move {group.label} later"
            aria-disabled={groupIndex === groups.length - 1 || undefined}
            onclick={(event) => keepingFocus(buttonOf(event), () => moves.group(group, groupIndex + 1))}
          >
            <Icon name="down" />
          </button>
          <span class="spacer"></span>
        {/if}
      </header>
      <ol>
        {#each group.columns as column, index (column.id)}
          <li class={{ lifted: moves.lifted === column.id }}>
            <span
              class="grip"
              role="presentation"
              title="Drag to reorder"
              onpointerdown={(event) => moves.lift(event, column)}
            >
              <Icon name="grip" />
            </span>
            <span class="name">{plainStatName(column.kind)}</span>
            {#if column.short !== plainStatName(column.kind)}<span class="short">{column.short}</span>{/if}
            <button
              type="button"
              class="tool"
              aria-label="Move {column.name} earlier"
              title="Move earlier"
              aria-disabled={index === 0 || undefined}
              onclick={(event) => keepingFocus(buttonOf(event), () => moves.column(group, column, index - 1))}
            >
              <Icon name="up" />
            </button>
            <button
              type="button"
              class="tool"
              aria-label="Move {column.name} later"
              title="Move later"
              aria-disabled={index === group.columns.length - 1 || undefined}
              onclick={(event) => keepingFocus(buttonOf(event), () => moves.column(group, column, index + 1))}
            >
              <Icon name="down" />
            </button>
            <button
              type="button"
              class="tool"
              aria-label="Remove {column.name}"
              title="Remove"
              aria-disabled={columns.length <= MIN_COLUMNS || undefined}
              data-remove
              onclick={(event) => remove(buttonOf(event), column)}
            >
              <Icon name="close" />
            </button>
          </li>
        {/each}
      </ol>
    </section>
  {/each}
</div>

<style>
  .note {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .groups {
    display: grid;
    gap: var(--space-4);
  }

  header {
    display: flex;
    align-items: center;
    min-height: var(--target-min);
    border-bottom: 1px solid var(--border-strong);
  }

  h3 {
    flex: 1;
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    font-weight: var(--weight-medium);
  }

  .spacer {
    width: var(--target-min);
  }

  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    min-height: 36px;
    border-bottom: 1px solid var(--border);
    font-size: var(--fs-md);
    transition: background-color var(--duration-fast) var(--ease-out);
  }

  li:hover,
  .lifted {
    background: var(--surface-hover);
  }

  .grip {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--target-min);
    height: 36px;
    color: var(--text-faint);
    cursor: grab;
    touch-action: none;
  }

  .dragging,
  .dragging .grip {
    cursor: grabbing;
  }

  .lifted .grip {
    color: var(--text);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .short {
    flex: none;
    margin: 0 var(--space-2);
    color: var(--text-faint);
    font-size: var(--fs-xs);
    white-space: nowrap;
  }

  .tool {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--target-min);
    height: var(--target-min);
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
    transition: color var(--duration-fast) var(--ease-out);
  }

  .tool:hover {
    color: var(--text);
  }

  .tool[aria-disabled="true"] {
    opacity: 0.35;
    cursor: not-allowed;
  }
</style>
