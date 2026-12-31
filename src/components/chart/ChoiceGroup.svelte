<script lang="ts" module>
  import type { ChartIconName } from "../../lib/chart/ui-types";

  export interface ChoiceOption<T> {
    value: T;
    label: string;
    hint?: string;
    text?: string;
    icon?: ChartIconName;
    line?: { width: number; pattern: string };
  }
</script>

<script lang="ts" generics="T extends string | number">
  import { steppedIndex } from "../../lib/chart/roving";
  import { withKey } from "../../lib/chart/panels";
  import ChartIcon from "./ChartIcon.svelte";

  interface Props {
    label: string;
    value: T | null;
    options: readonly ChoiceOption<T>[];
    onchange: (value: T) => void;
    compact?: boolean;
  }

  let { label, value, options, onchange, compact = false }: Props = $props();

  const stop = $derived(Math.max(0, options.findIndex((option) => option.value === value)));

  function onkeydown(event: KeyboardEvent & { currentTarget: EventTarget & HTMLDivElement }) {
    const next = steppedIndex(event.key, stop, options.length, "both");
    const option = next === null ? undefined : options[next];
    if (next === null || !option) return;
    event.preventDefault();
    event.stopPropagation();
    onchange(option.value);
    event.currentTarget.querySelectorAll<HTMLButtonElement>("[role=radio]")[next]?.focus();
  }
</script>

<div class={["segmented", { compact }]} role="radiogroup" aria-label={label} tabindex="-1" {onkeydown}>
  {#each options as option, index (option.value)}
    {const visual = $derived(option.icon !== undefined || option.line !== undefined)}
    <button
      type="button"
      role="radio"
      class={{ visual }}
      aria-checked={option.value === value}
      aria-label={visual ? option.label : undefined}
      title={withKey(option.label, option.hint)}
      tabindex={index === stop ? 0 : -1}
      onclick={() => onchange(option.value)}
    >
      {#if option.icon}
        <ChartIcon name={option.icon} size={16} />
      {:else if option.line}
        <svg width="20" height="16" viewBox="0 0 20 16" aria-hidden="true" focusable="false">
          <path
            d="M3 8h14"
            stroke="currentColor"
            stroke-width={option.line.width}
            stroke-linecap="round"
            stroke-dasharray={option.line.pattern || undefined}
          />
        </svg>
      {:else}
        {option.text ?? option.label}
      {/if}
    </button>
  {/each}
</div>

<style>
  .segmented {
    display: inline-flex;
    flex: none;
    max-width: 100%;
    padding: 2px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
  }

  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-1);
    min-width: 24px;
    min-height: 26px;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    font-weight: var(--weight-medium);
    white-space: nowrap;
    cursor: pointer;
  }

  button:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  button[aria-checked="true"] {
    background: var(--accent);
    color: var(--accent-contrast);
  }

  .compact button {
    min-height: 24px;
    font-size: var(--fs-xs);
  }

  .visual {
    width: 28px;
    padding: 0;
  }
</style>
