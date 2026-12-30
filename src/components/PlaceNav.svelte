<script lang="ts">
  import Icon from "./ui/Icon.svelte";
  import { PLACES, placeShortcut } from "../lib/places";
  import { app, type View } from "../lib/state.svelte";

  interface Props {
    current: View | null;
  }

  let { current }: Props = $props();
</script>

<nav aria-label="Main">
  {#each PLACES as place (place.view)}
    <button
      type="button"
      data-place={place.view}
      aria-current={place.view === current ? "page" : undefined}
      aria-label={place.name}
      title="{place.name} ({placeShortcut(place.view)})"
      onclick={() => (app.view = place.view === current ? "monitor" : place.view)}
    >
      <Icon name={place.icon} size={18} />
    </button>
  {/each}
</nav>

<style>
  nav {
    display: flex;
    flex: none;
    gap: var(--space-1);
  }

  button {
    display: inline-grid;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out);
  }

  button:hover,
  button[aria-current] {
    background: var(--surface-hover);
    color: var(--text);
  }
</style>
