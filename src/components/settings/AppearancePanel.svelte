<script lang="ts">
  import AppearanceSetting from "./AppearanceSetting.svelte";
  import SettingsGroup from "./SettingsGroup.svelte";
  import Button from "../ui/Button.svelte";
  import Icon from "../ui/Icon.svelte";
  import type { AppearanceKey } from "../../lib/appearance";
  import { MAX_COLUMNS, chosenColumns } from "../../lib/columns";
  import { preview } from "../../lib/preview.svelte";
  import { app } from "../../lib/state.svelte";
  import type { Settings } from "../../lib/types";

  interface Props {
    settings: Settings;
    found: string | null;
  }

  let { settings, found }: Props = $props();
  const id = $props.id();

  const ROWS_AND_COLUMNS = "Rows and columns";
  const GROUPS: readonly (readonly [string, readonly AppearanceKey[]])[] = [
    ["Theme and size", ["theme", "textSize", "density"]],
    ["Colour", ["palette", "coloredValues"]],
    [ROWS_AND_COLUMNS, ["highlight", "highlightStat", "showClanTags"]],
  ];

  const columnCount = $derived(chosenColumns(settings.columns).length);

  function openTour() {
    preview.clear();
    app.setup = "tour";
  }
</script>

{#each GROUPS as [title, keys] (title)}
  <SettingsGroup {title}>
    {#each keys as key (key)}
      <AppearanceSetting {key} {settings} found={found === key} />
    {/each}
    {#if title === ROWS_AND_COLUMNS}
      <div class="linked" data-setting="columns" data-found={found === "columns" || undefined}>
        <div>
          <p class="label">Columns</p>
          <p class="description" id="{id}-columns">
            The statistics each table shows. You use {columnCount} of {MAX_COLUMNS}.
          </p>
        </div>
        <Button aria-describedby="{id}-columns" onclick={() => (app.view = "columns")}>
          Customize columns
          <Icon name="next" />
        </Button>
      </div>
    {/if}
  </SettingsGroup>
{/each}

<SettingsGroup title="Tour">
  <div class="linked" data-setting="tour" data-found={found === "tour" || undefined}>
    <div>
      <p class="label">Appearance tour</p>
      <p class="description" id="{id}-description">Walk through the appearance options with a live preview.</p>
    </div>
    <Button id="appearance-tour" aria-describedby="{id}-description" onclick={openTour}>Take the appearance tour</Button>
  </div>
</SettingsGroup>

<style>
  .linked {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-5);
    min-height: 40px;
  }

  p {
    margin: 0;
  }

  .label {
    font-size: var(--fs-md);
  }

  .description {
    margin-top: 2px;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }
</style>
