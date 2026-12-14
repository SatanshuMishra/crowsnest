<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import { focusOnLeave, modalKeys } from "../../lib/modal";
  import IconButton from "../ui/IconButton.svelte";

  interface Props {
    title: string;
    width: string;
    height?: string;
    onclose: () => void;
    locked?: boolean;
    focus?: () => HTMLElement | null | undefined;
    children: Snippet;
  }

  let { title, width, height, onclose, locked = false, focus, children }: Props = $props();
  const id = $props.id();
  const returnFocus = document.activeElement;

  let card = $state<HTMLDivElement>();
  let heading = $state<HTMLHeadingElement>();

  $effect(() => focusOnLeave(returnFocus));

  $effect(() => {
    void tick().then(() => {
      const first = focus?.() ?? card?.querySelector<HTMLElement>("input, textarea, select, button");
      (first ?? heading)?.focus({ preventScroll: true });
    });
  });

  function dismiss(): void {
    if (!locked) onclose();
  }

  function onpointerdown(event: PointerEvent): void {
    if (event.target === event.currentTarget) dismiss();
  }
</script>

<div class="scrim" role="presentation" {onpointerdown}>
  <div
    bind:this={card}
    class="dialog"
    style:width
    style:height
    role="dialog"
    aria-modal="true"
    aria-labelledby="{id}-title"
    tabindex="-1"
    {@attach modalKeys(dismiss, () => heading)}
  >
    <header class="dialog-head">
      <h2 id="{id}-title" tabindex="-1" bind:this={heading}>{title}</h2>
      <IconButton icon="close" label="Close" disabled={locked} onclick={dismiss} />
    </header>
    {@render children()}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    z-index: 45;
    inset: 0;
    display: grid;
    place-items: center;
    background: var(--scrim);
    animation: fade var(--duration-base) var(--ease-out);
  }

  .dialog {
    display: flex;
    flex-direction: column;
    max-width: calc(100vw - var(--space-6) - var(--space-4));
    max-height: calc(100vh - var(--space-6) - var(--space-4));
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-xl);
    background: var(--surface-raised);
    box-shadow: var(--shadow-pop);
    outline: none;
    overflow: hidden;
    animation: rise var(--duration-base) var(--ease-out);
  }

  .dialog-head {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-4) var(--space-3) var(--space-5);
    border-bottom: 1px solid var(--border);
  }

  h2 {
    min-width: 0;
    margin: 0;
    overflow: hidden;
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-weight: var(--weight-strong);
    letter-spacing: var(--tracking-display);
    text-overflow: ellipsis;
    white-space: nowrap;
    outline: none;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  @keyframes rise {
    from {
      opacity: 0;
      translate: 0 4px;
    }
  }
</style>
