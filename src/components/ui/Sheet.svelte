<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    open: boolean;
    labelledBy: string;
    width?: "narrow" | "wide";
    onclose: () => void;
    children: Snippet;
  }

  let { open, labelledBy, width = "narrow", onclose, children }: Props = $props();

  let dialog = $state<HTMLDialogElement>();

  $effect(() => {
    if (!dialog) {
      return;
    }
    if (open && !dialog.open) {
      dialog.show();
    } else if (!open && dialog.open) {
      dialog.close();
    }
  });

  function onBackdrop(event: MouseEvent) {
    if (event.target === dialog) {
      dialog?.close();
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && dialog?.open && !event.defaultPrevented) {
      event.preventDefault();
      dialog.close();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<dialog bind:this={dialog} class="sheet" aria-labelledby={labelledBy} {onclose} onclick={onBackdrop}>
  <div class="panel {width}">
    {@render children()}
  </div>
</dialog>

<style>
  .sheet {
    position: fixed;
    inset: var(--titlebar-height) 0 0 0;
    z-index: 2;
    width: auto;
    height: auto;
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: color-mix(in srgb, var(--bg) 55%, transparent);
    color: var(--text);
    opacity: 0;
    transition:
      opacity var(--duration-base) var(--ease-out),
      display var(--duration-base) allow-discrete;
  }

  .sheet[open] {
    opacity: 1;
  }

  .panel {
    position: absolute;
    inset: 0 0 0 auto;
    overflow-y: auto;
    border-left: 1px solid var(--border);
    background: var(--surface-raised);
    box-shadow: var(--shadow-pop);
    translate: var(--space-5) 0;
    transition: translate var(--duration-base) var(--ease-out);
    --table-surface: var(--surface-raised);
    --skeleton: var(--border);
  }

  .narrow {
    width: min(100vw, var(--sheet-width));
  }

  .wide {
    width: min(100vw, var(--sheet-wide-width));
  }

  .sheet[open] .panel {
    translate: 0 0;
  }

  @starting-style {
    .sheet[open] {
      opacity: 0;
    }

    .sheet[open] .panel {
      translate: var(--space-5) 0;
    }
  }
</style>
