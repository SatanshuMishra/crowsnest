<script lang="ts" module>
  import type { ChartIconName } from "../../lib/chart/ui-types";

  export type MenuEntry =
    | {
        kind: "action";
        id: string;
        label: string;
        icon?: ChartIconName;
        hint?: string;
        danger?: boolean;
        disabled?: boolean;
      }
    | { kind: "check"; id: string; label: string; checked: boolean; hint?: string; radio?: boolean }
    | { kind: "heading"; label: string }
    | { kind: "separator" };
</script>

<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import { focusStep } from "../../lib/chart/roving";
  import { placeMenu, type MenuPlacement } from "../../lib/chart/panels";
  import ChartIcon from "./ChartIcon.svelte";
  import ChartIconButton from "./ChartIconButton.svelte";

  interface Props {
    icon: ChartIconName;
    label: string;
    entries: readonly MenuEntry[];
    onpick: (id: string) => void;
    tip?: string;
    placement?: MenuPlacement;
    small?: boolean;
    class?: string;
  }

  let { icon, label, entries, onpick, tip, placement = "below", small = false, class: className = "" }: Props = $props();

  const menuId = $props.id();
  let open = $state(false);
  let trigger: HTMLButtonElement | undefined = $state();

  function close(returnFocus: boolean) {
    open = false;
    if (returnFocus) trigger?.focus();
  }

  function items(menu: HTMLElement): HTMLElement[] {
    return Array.from(menu.querySelectorAll<HTMLElement>("[role^=menuitem]:not([aria-disabled=true])"));
  }

  const opened: Attachment<HTMLElement> = (menu) => {
    menu.showPopover();
    const anchor = trigger?.getBoundingClientRect();
    if (anchor) {
      const spot = placeMenu(
        anchor,
        { width: menu.offsetWidth, height: menu.offsetHeight },
        { width: window.innerWidth, height: window.innerHeight },
        placement,
      );
      menu.style.left = `${spot.left}px`;
      menu.style.top = `${spot.top}px`;
    }
    items(menu)[0]?.focus();
    const outside = (event: PointerEvent) => {
      const target = event.target;
      if (target instanceof Node && (menu.contains(target) || trigger?.contains(target))) return;
      close(false);
    };
    const dismiss = () => close(false);
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("resize", dismiss);
    window.addEventListener("blur", dismiss);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("resize", dismiss);
      window.removeEventListener("blur", dismiss);
    };
  };

  function onkeydown(event: KeyboardEvent & { currentTarget: EventTarget & HTMLDivElement }) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close(true);
      return;
    }
    if (event.key === "Tab") {
      close(false);
      return;
    }
    focusStep(event, items(event.currentTarget), "vertical");
    event.stopPropagation();
  }

  function pick(id: string, keep: boolean) {
    if (!keep) close(true);
    onpick(id);
  }
</script>

<ChartIconButton
  bind:element={trigger}
  {icon}
  {label}
  {tip}
  {small}
  class={className}
  aria-haspopup="menu"
  aria-expanded={open}
  aria-controls={open ? menuId : undefined}
  onclick={() => (open ? close(false) : (open = true))}
/>

{#if open}
  <div class="menu" id={menuId} popover="manual" role="menu" aria-label={label} tabindex="-1" {onkeydown} {@attach opened}>
    {#each entries as entry, index (index)}
      {#if entry.kind === "separator"}
        <div class="separator" role="separator"></div>
      {:else if entry.kind === "heading"}
        <div class="heading" role="presentation">{entry.label}</div>
      {:else if entry.kind === "check"}
        <button
          type="button"
          class="item"
          role={entry.radio ? "menuitemradio" : "menuitemcheckbox"}
          aria-checked={entry.checked}
          tabindex="-1"
          onclick={() => pick(entry.id, true)}
        >
          <span class="mark" aria-hidden="true"></span>
          <span class="label">{entry.label}</span>
          {#if entry.hint}<kbd>{entry.hint}</kbd>{/if}
          <span class="mark" aria-hidden="true">
            {#if entry.checked}<ChartIcon name="check" size={14} />{/if}
          </span>
        </button>
      {:else}
        <button
          type="button"
          class="item"
          class:danger={entry.danger}
          role="menuitem"
          tabindex="-1"
          aria-disabled={entry.disabled || undefined}
          onclick={() => !entry.disabled && pick(entry.id, false)}
        >
          {#if entry.icon}
            <ChartIcon name={entry.icon} size={16} />
          {:else}
            <span class="mark" aria-hidden="true"></span>
          {/if}
          <span class="label">{entry.label}</span>
          {#if entry.hint}<kbd>{entry.hint}</kbd>{/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .menu {
    position: fixed;
    inset: auto;
    min-width: 12rem;
    max-height: calc(100vh - var(--space-4));
    margin: 0;
    padding: var(--space-1);
    overflow-y: auto;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
    box-shadow: var(--shadow-pop);
    color: var(--text);
    animation: rise var(--duration-base) var(--ease-out);
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    min-height: 30px;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text);
    font-size: var(--fs-sm);
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
  }

  .item > :global(svg) {
    color: var(--text-muted);
  }

  .item:hover,
  .item:focus-visible {
    background: var(--surface-hover);
  }

  .item:focus-visible {
    outline-offset: -2px;
  }

  .label {
    flex: 1;
  }

  .danger,
  .danger > :global(svg) {
    color: var(--danger);
  }

  .item[aria-disabled="true"] {
    opacity: 0.4;
    cursor: default;
  }

  .mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 16px;
    color: var(--text);
  }

  .heading {
    padding: var(--space-2) var(--space-2) var(--space-1);
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  .separator {
    height: 1px;
    margin: var(--space-1) 0;
    background: var(--border);
  }

  kbd {
    min-width: var(--space-4);
    padding: 0 var(--space-1);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    font-family: var(--font-ui);
    font-size: var(--fs-xs);
    line-height: 1.5;
    text-align: center;
  }

  @keyframes rise {
    from {
      opacity: 0;
      translate: 0 4px;
    }
  }
</style>
