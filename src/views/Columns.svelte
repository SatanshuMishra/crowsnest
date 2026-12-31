<script lang="ts" module>
  type BuilderTab = "choose" | "arrange";

  let rememberedTab: BuilderTab = "choose";
</script>

<script lang="ts">
  import ColumnHelp from "../components/columns/ColumnHelp.svelte";
  import ColumnMockup from "../components/columns/ColumnMockup.svelte";
  import ColumnOrder from "../components/columns/ColumnOrder.svelte";
  import ColumnPicker from "../components/columns/ColumnPicker.svelte";
  import ColumnPresets from "../components/columns/ColumnPresets.svelte";
  import Icon from "../components/ui/Icon.svelte";
  import SaveError from "../components/ui/SaveError.svelte";
  import TabList from "../components/ui/TabList.svelte";
  import { ColumnChoice } from "../lib/columnChoice.svelte";
  import { ColumnHelpTip } from "../lib/columnHelp.svelte";
  import { MAX_COLUMNS, columnGroups, sitsSideBySide, textScale } from "../lib/columns";
  import { focusViewHeading } from "../lib/focus";
  import { app } from "../lib/state.svelte";
  import { leftOutNote } from "../lib/team";
  import type { Settings } from "../lib/types";

  interface Props {
    settings: Settings;
  }

  let { settings }: Props = $props();
  const id = $props.id();

  const TABS: ReadonlyArray<{ id: BuilderTab; name: string }> = [
    { id: "choose", name: "Choose" },
    { id: "arrange", name: "Arrange" },
  ];

  const choice = new ColumnChoice(() => settings);
  const tip = new ColumnHelpTip(`${id}-help`);

  let tab = $state<BuilderTab>(rememberedTab);
  let windowWidth = $state(0);
  let barHeight = $state(0);

  const source = $derived(app.snapshot?.battle?.statSource ?? null);
  const leftOut = $derived(source ? leftOutNote(settings.columns, source) : null);
  const stacks = $derived(
    windowWidth > 0 &&
      !sitsSideBySide(columnGroups(choice.shown.columns), windowWidth, textScale(settings.textSize)),
  );

  function show(next: BuilderTab) {
    tab = next;
    rememberedTab = next;
  }
</script>

<svelte:window bind:innerWidth={windowWidth} />

<main>
  <section class="stage" aria-labelledby="{id}-title">
    <header>
      <button type="button" class="back" aria-label="Back to Appearance" onclick={() => app.leaveColumns()}>
        <Icon name="back" size={14} />
        Appearance
      </button>
      <h1 id="{id}-title" tabindex="-1" {@attach focusViewHeading}>Customize columns</h1>
      <p>Show up to {MAX_COLUMNS} statistics for every player. Point at one to see what it means.</p>
    </header>
    <SaveError />
    <ColumnMockup settings={choice.shown} />
    {#if stacks || leftOut}
      <p>
        {#if stacks}With these columns, one team sits below the other at this window size.{/if}
        {leftOut ?? ""}
      </p>
    {/if}
  </section>

  <section class="options" aria-label="Column options" data-scroll-root style:--picker-top="calc({barHeight}px - var(--space-5))">
    <ColumnPresets {choice} />
    <div class="bar" bind:offsetHeight={barHeight}>
      <TabList label="Columns" tabs={TABS} value={tab} idPrefix={id} onchange={show} />
      <p class={["count", { nudged: choice.nudged }]} aria-live="polite">
        <span class="num">{choice.columns.length} of {MAX_COLUMNS} columns</span>
        {#if choice.full}<span class="hint">Clear one to add another</span>{/if}
      </p>
    </div>
    <div class="tab" role="tabpanel" id="{id}-panel-{tab}" aria-labelledby="{id}-tab-{tab}">
      {#if tab === "choose"}
        <ColumnPicker
          columns={choice.columns}
          full={choice.full}
          {tip}
          onchange={choice.apply}
          onrefused={choice.nudge}
        />
      {:else}
        <ColumnOrder columns={choice.columns} onchange={choice.apply} />
      {/if}
    </div>
  </section>
</main>

<ColumnHelp {tip} {settings} />

<style>
  main {
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--column-options-width);
    height: 100%;
  }

  .stage,
  .options {
    position: relative;
    min-height: 0;
    overflow-y: auto;
  }

  .stage {
    display: grid;
    align-content: start;
    gap: var(--space-4);
    padding: var(--space-5) var(--space-5) var(--space-4);
  }

  .options {
    padding: var(--space-5) var(--space-5) var(--space-6);
    scroll-padding-top: calc(var(--picker-top) + var(--space-6) + var(--space-3));
    border-left: 1px solid var(--border);
  }

  header {
    display: grid;
    justify-items: start;
    gap: var(--space-1);
  }

  .back {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: var(--target-min);
    margin-left: calc(-1 * var(--space-1));
    padding: 0 var(--space-2) 0 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    cursor: pointer;
    transition: color var(--duration-fast) var(--ease-out);
  }

  .back:hover {
    color: var(--text);
  }

  h1 {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-weight: var(--weight-strong);
    letter-spacing: var(--tracking-display);
  }

  p {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .bar {
    position: sticky;
    top: calc(-1 * var(--space-5));
    z-index: 2;
    display: grid;
    margin-top: var(--space-4);
    background: var(--bg);
  }

  .bar > :global(*) {
    grid-area: 1 / 1;
  }

  .count {
    display: grid;
    align-self: center;
    justify-self: end;
    line-height: 1.25;
    text-align: right;
    transition: color var(--duration-fast) var(--ease-out);
  }

  .hint {
    font-size: var(--fs-xs);
  }

  .nudged {
    color: var(--warning);
  }

  .tab {
    display: grid;
    gap: var(--space-3);
    padding-top: var(--space-2);
  }
</style>
