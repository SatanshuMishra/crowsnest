<script lang="ts" module>
  export type { MenuEntry } from "./MenuPopover.svelte";
</script>

<script lang="ts">
  import type { MenuPlacement } from "../../lib/chart/panels";
  import type { ChartIconName } from "../../lib/chart/ui-types";
  import ChartIconButton from "./ChartIconButton.svelte";
  import MenuPopover, { type MenuEntry } from "./MenuPopover.svelte";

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

{#if open && trigger}
  <MenuPopover
    id={menuId}
    {label}
    {entries}
    anchor={trigger.getBoundingClientRect()}
    {placement}
    owner={trigger}
    {onpick}
    onclose={close}
  />
{/if}
