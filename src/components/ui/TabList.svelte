<script lang="ts" generics="T extends string">
  interface Tab {
    id: T;
    name: string;
  }

  interface Props {
    label: string;
    tabs: readonly Tab[];
    value: T;
    idPrefix: string;
    onchange: (value: T) => void;
  }

  let { label, tabs, value, idPrefix, onchange }: Props = $props();

  let tablist = $state<HTMLElement>();

  function tabIndexFor(key: string, current: number): number | null {
    switch (key) {
      case "ArrowRight":
        return (current + 1) % tabs.length;
      case "ArrowLeft":
        return (current - 1 + tabs.length) % tabs.length;
      case "Home":
        return 0;
      case "End":
        return tabs.length - 1;
      default:
        return null;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    const target = tabIndexFor(
      event.key,
      tabs.findIndex((tab) => tab.id === value),
    );
    const next = target === null ? undefined : tabs[target];
    if (!next) {
      return;
    }
    event.preventDefault();
    onchange(next.id);
    tablist?.querySelector<HTMLElement>(`[data-tab="${next.id}"]`)?.focus();
  }
</script>

<div class="tabs" role="tablist" aria-label={label} bind:this={tablist}>
  {#each tabs as tab (tab.id)}
    <button
      type="button"
      role="tab"
      id="{idPrefix}-tab-{tab.id}"
      data-tab={tab.id}
      aria-selected={value === tab.id}
      aria-controls="{idPrefix}-panel-{tab.id}"
      tabindex={value === tab.id ? 0 : -1}
      onclick={() => onchange(tab.id)}
      {onkeydown}
    >
      <span class="tab-label" data-label={tab.name}>{tab.name}</span>
    </button>
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    gap: var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  button {
    min-height: var(--target-min);
    padding: var(--space-2) 0;
    border: 0;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-md);
    cursor: pointer;
    transition:
      color var(--duration-fast) var(--ease-out),
      box-shadow var(--duration-fast) var(--ease-out);
  }

  button:hover {
    color: var(--text);
  }

  button[aria-selected="true"] {
    color: var(--text);
    font-weight: var(--weight-strong);
    box-shadow: inset 0 -2px 0 var(--text);
  }

  .tab-label {
    display: inline-grid;
  }

  .tab-label::after {
    content: attr(data-label) / "";
    height: 0;
    overflow: hidden;
    font-weight: var(--weight-strong);
    visibility: hidden;
  }
</style>
