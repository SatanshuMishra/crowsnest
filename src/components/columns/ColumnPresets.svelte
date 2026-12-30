<script lang="ts">
  import { PRESETS, presetOf } from "../../lib/columns";
  import type { ColumnChoice } from "../../lib/columnChoice.svelte";

  interface Props {
    choice: ColumnChoice;
  }

  let { choice }: Props = $props();
  const id = $props.id();

  const OWN = "own";
  const current = $derived(presetOf(choice.columns) ?? OWN);
  const sets = $derived([
    ...PRESETS,
    ...(choice.own ? [{ id: OWN, label: "Your own", about: "The last set you put together.", columns: choice.own }] : []),
  ]);
  const pointed = $derived(choice.trial === null ? null : (sets.find((set) => set.columns === choice.trial) ?? null));
  const note = $derived(
    pointed === null ? "Ready-made sets. Pick one, then change what you like." : pointed.about,
  );
</script>

<div class="presets">
  <h3 id="{id}-label">Presets</h3>
  <p class="note" id="{id}-note">{note}</p>
  <div class="choices" role="group" aria-labelledby="{id}-label" aria-describedby="{id}-note">
    {#each sets as set (set.id)}
      <button
        type="button"
        aria-pressed={current === set.id}
        onmouseenter={() => choice.tryOut(set.columns)}
        onmouseleave={() => choice.tryOut(null)}
        onfocus={(event) => event.currentTarget.matches(":focus-visible") && choice.tryOut(set.columns)}
        onblur={() => choice.tryOut(null)}
        onclick={() => choice.apply([...set.columns])}
      >
        {set.label}
      </button>
    {/each}
  </div>
</div>

<style>
  .presets {
    display: grid;
    gap: var(--space-1);
  }

  h3 {
    margin: 0;
    font-size: var(--fs-md);
    font-weight: var(--weight-strong);
  }

  .note {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  @media (max-width: 1060px) {
    .note {
      min-height: 2lh;
    }
  }

  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: 1px;
    margin-top: var(--space-1);
    overflow: hidden;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--border-strong);
  }

  button {
    flex: 1 0 auto;
    min-height: var(--target-min);
    padding: 0 var(--space-2);
    border: 0;
    background: var(--bg);
    color: var(--text-muted);
    font-size: var(--fs-sm);
    white-space: nowrap;
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out);
  }

  button:hover {
    color: var(--text);
  }

  button:focus-visible {
    outline-offset: -2px;
  }

  button[aria-pressed="true"] {
    background: var(--accent);
    color: var(--accent-contrast);
  }
</style>
