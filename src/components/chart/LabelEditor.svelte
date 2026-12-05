<script lang="ts">
  import { tick, untrack } from "svelte";
  import { patchShips } from "../../lib/chart/actions";
  import { overlays } from "../../lib/chart/overlays.svelte";
  import { chart } from "../../lib/chart/store.svelte";
  import type { LabelRequest } from "../../lib/chart/ui-types";
  import { focusOnLeave } from "../../lib/modal";
  import { placePopover, type Placement } from "../../lib/popover";

  const MARGIN = 8;
  const GAP = 6;
  const LABEL_LIMIT = 28;
  const id = $props.id();

  let panel = $state<HTMLDivElement>();
  let input = $state<HTMLInputElement>();
  let text = $state("");
  let placement = $state.raw<Placement | null>(null);
  let shownFor: LabelRequest | null = null;
  let returnFocus: Element | null = null;

  const request = $derived(overlays.label);

  function opened(next: LabelRequest): void {
    if (shownFor === null) returnFocus = document.activeElement;
    shownFor = next;
    const element = chart.elementById(next.elementId);
    text = element?.kind === "ship" ? element.label : "";
    placement = null;
    void tick().then(() => {
      if (shownFor !== next || !panel) return;
      const width = panel.offsetWidth;
      placement = placePopover(
        { top: next.at[1] - GAP, bottom: next.at[1] + GAP, left: next.at[0], right: next.at[0] + width },
        { width: innerWidth, height: innerHeight, top: 0, margin: MARGIN },
        { width, height: panel.offsetHeight },
      );
      return tick();
    }).then(() => {
      if (shownFor !== next) return;
      input?.focus({ preventScroll: true });
      input?.select();
    });
  }

  function closed(): void {
    if (shownFor === null) return;
    shownFor = null;
    const target = returnFocus;
    returnFocus = null;
    focusOnLeave(target)();
  }

  $effect(() => {
    const next = overlays.label;
    untrack(() => (next ? opened(next) : closed()));
  });

  function dismiss(): void {
    overlays.label = null;
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "Enter" || !request) return;
    event.preventDefault();
    patchShips([request.elementId], { label: text.trim() });
    dismiss();
  }

  $effect(() => {
    if (!request) return;
    const onoutside = (event: PointerEvent) => {
      if (event.target instanceof Node && panel?.contains(event.target)) return;
      dismiss();
    };
    const onescape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      dismiss();
    };
    addEventListener("pointerdown", onoutside, true);
    addEventListener("keydown", onescape, true);
    return () => {
      removeEventListener("pointerdown", onoutside, true);
      removeEventListener("keydown", onescape, true);
    };
  });
</script>

{#if request}
  <div
    bind:this={panel}
    class="popover"
    class:placed={placement !== null}
    style:left={placement ? `${placement.left}px` : undefined}
    style:top={placement && placement.top !== null ? `${placement.top}px` : undefined}
    style:bottom={placement && placement.bottom !== null ? `${placement.bottom}px` : undefined}
    role="dialog"
    aria-labelledby="{id}-label"
  >
    <label class="field">
      <span class="field-label" id="{id}-label">Label</span>
      <input
        bind:this={input}
        bind:value={text}
        {onkeydown}
        type="text"
        placeholder="Player, division or role"
        maxlength={LABEL_LIMIT}
        spellcheck="false"
        aria-describedby="{id}-note"
      />
    </label>
    <p class="picker-foot" id="{id}-note">Shown under the ship instead of its name. Enter saves, Esc cancels.</p>
  </div>
{/if}

<style>
  .popover {
    position: fixed;
    z-index: 60;
    width: 18rem;
    max-width: calc(100vw - var(--space-4));
    padding: var(--space-3);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
    box-shadow: var(--shadow-pop);
    visibility: hidden;
  }

  .popover.placed {
    visibility: visible;
    animation: rise var(--duration-base) var(--ease-out);
  }

  .field {
    display: grid;
    gap: var(--space-1);
    margin: 0;
  }

  .field-label {
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .field input {
    width: 100%;
    min-height: 30px;
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg);
    font-size: var(--fs-sm);
  }

  .picker-foot {
    margin: var(--space-2) var(--space-1) var(--space-1);
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  @keyframes rise {
    from {
      opacity: 0;
      translate: 0 4px;
    }
  }
</style>
