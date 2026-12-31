<script lang="ts">
  import type { ChartIconName, ShipGlyph } from "../../lib/chart/ui-types";
  import { withKey } from "../../lib/chart/panels";
  import ChartIcon from "./ChartIcon.svelte";
  import ClassGlyph from "./ClassGlyph.svelte";

  interface Props {
    label: string;
    active: boolean;
    onclick: () => void;
    hint?: string;
    icon?: ChartIconName;
    glyph?: ShipGlyph;
    corner?: boolean;
  }

  let { label, active, onclick, hint, icon, glyph, corner = false }: Props = $props();
</script>

<button
  type="button"
  class={["dock-button", { active }]}
  aria-pressed={active}
  aria-label={label}
  title={withKey(label, hint)}
  {onclick}
>
  {#if glyph}
    <ClassGlyph cls={glyph.cls} side={glyph.side} size={18} />
  {:else if icon}
    <ChartIcon name={icon} size={18} />
  {/if}
  {#if corner}
    <span class="corner" aria-hidden="true"></span>
  {/if}
</button>

<style>
  .dock-button {
    position: relative;
    display: grid;
    flex: none;
    place-items: center;
    width: var(--dock-button);
    height: var(--dock-button);
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out);
  }

  .dock-button:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .active,
  .active:hover {
    background: var(--accent);
    color: var(--accent-contrast);
  }

  .corner {
    position: absolute;
    right: 3px;
    bottom: 3px;
    width: 0;
    height: 0;
    border-bottom: 4px solid currentColor;
    border-left: 4px solid transparent;
    opacity: 0.7;
  }
</style>
