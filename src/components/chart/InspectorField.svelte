<script lang="ts" module>
  export interface FieldIds {
    label: string;
    described: string | undefined;
  }
</script>

<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    children: Snippet<[FieldIds]>;
    note?: string;
    error?: string | null;
  }

  let { label, children, note, error = null }: Props = $props();
  const id = $props.id();
  const described = $derived(error ? `${id}-error` : note ? `${id}-note` : undefined);
</script>

<div class="field">
  <span class="field-label" id="{id}-label">{label}</span>
  {@render children({ label: `${id}-label`, described })}
  {#if error}
    <p class="field-error" id="{id}-error" role="alert">{error}</p>
  {:else if note}
    <p class="field-note" id="{id}-note">{note}</p>
  {/if}
</div>

<style>
  .field {
    display: grid;
    gap: var(--space-1);
    min-width: 0;
    margin: 0;
  }

  .field > :global(.segmented) {
    justify-self: start;
  }

  .field-label {
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .field-note,
  .field-error {
    margin: 0;
    font-size: var(--fs-xs);
  }

  .field-note {
    color: var(--text-faint);
  }

  .field-error {
    color: var(--danger);
  }
</style>
