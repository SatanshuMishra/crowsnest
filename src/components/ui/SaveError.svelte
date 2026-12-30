<script lang="ts">
  import Icon from "./Icon.svelte";
  import { app } from "../../lib/state.svelte";
</script>

{#if app.saveError}
  <p role="alert">
    <Icon name="error" />
    <span>Your last change was not saved: {app.saveError}</span>
  </p>
{/if}

<style>
  p {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    margin: 0;
    color: var(--danger);
    font-size: var(--fs-md);
  }
</style>
