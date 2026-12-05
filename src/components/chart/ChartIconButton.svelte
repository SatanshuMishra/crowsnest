<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";
  import type { ChartIconName } from "../../lib/chart/ui-types";
  import { withKey } from "../../lib/chart/panels";
  import ChartIcon from "./ChartIcon.svelte";

  interface Props extends Omit<HTMLButtonAttributes, "disabled" | "title"> {
    icon: ChartIconName;
    label: string;
    hint?: string;
    tip?: string;
    pressed?: boolean;
    unavailable?: boolean;
    small?: boolean;
    element?: HTMLButtonElement;
  }

  let {
    icon,
    label,
    hint,
    tip,
    pressed,
    unavailable = false,
    small = false,
    element = $bindable(),
    type = "button",
    class: className = "",
    onclick,
    ...rest
  }: Props = $props();

  function click(event: MouseEvent & { currentTarget: EventTarget & HTMLButtonElement }) {
    if (!unavailable) onclick?.(event);
  }
</script>

<button
  bind:this={element}
  {...rest}
  {type}
  class="icon-button {className}"
  class:small
  aria-label={label}
  title={withKey(tip ?? label, hint)}
  aria-pressed={pressed}
  aria-disabled={unavailable || undefined}
  onclick={click}
>
  <ChartIcon name={icon} size={small ? 16 : 18} />
</button>

<style>
  .icon-button {
    display: inline-grid;
    flex: none;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out),
      scale var(--duration-fast) var(--ease-out);
  }

  .icon-button:hover:not([aria-disabled="true"]) {
    background: var(--surface-hover);
    color: var(--text);
  }

  .icon-button:active:not([aria-disabled="true"]) {
    scale: 0.94;
  }

  .icon-button[aria-pressed="true"],
  .icon-button[aria-expanded="true"] {
    border-color: var(--border-strong);
    background: var(--surface-hover);
    color: var(--text);
  }

  .icon-button[aria-disabled="true"] {
    opacity: 0.4;
    cursor: default;
  }

  .small {
    width: 28px;
    height: 28px;
  }
</style>
