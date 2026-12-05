<script lang="ts">
  import { toggleLayer } from "../../lib/chart/actions";
  import { startSide } from "../../lib/chart/catalog.svelte";
  import { setPresent, startRename, togglePanel } from "../../lib/chart/chrome.svelte";
  import { overlays } from "../../lib/chart/overlays.svelte";
  import { countOf, LAYER_OPTIONS, plansOnMap, saveLabel } from "../../lib/chart/panels";
  import { chart } from "../../lib/chart/store.svelte";
  import Button from "../ui/Button.svelte";
  import ChartIcon from "./ChartIcon.svelte";
  import ChartIconButton from "./ChartIconButton.svelte";
  import MenuButton, { type MenuEntry } from "./MenuButton.svelte";

  interface Props {
    onmonitor?: () => void;
  }

  let { onmonitor }: Props = $props();

  const plan = $derived(chart.plan);
  const map = $derived(chart.currentMap);
  const mode = $derived(chart.currentMode);
  const side = $derived(plan && map ? startSide(map, mode, plan.team) : null);
  const setup = $derived(
    [map?.name ?? "Unknown map", mode.label, side ? `We start ${side}` : null].filter((part) => part !== null),
  );
  const setupLabel = $derived(`${setup.join(", ")}, change map, layout or side`);
  const save = $derived(saveLabel(chart.saveState));
  const panels = $derived(chart.ui.panels);
  const battle = $derived(chart.ui.present ? null : chart.ui.battle);
  const battlePlans = $derived(battle ? plansOnMap(chart.library, battle.mapId) : []);
  const onBattleMap = $derived(battle !== null && plan?.mapId === battle.mapId);

  const layerEntries = $derived<MenuEntry[]>([
    { kind: "heading", label: "Show" },
    ...LAYER_OPTIONS.map(
      (option): MenuEntry => ({
        kind: "check",
        id: option.id,
        label: option.label,
        hint: option.hint,
        checked: chart.ui.layers[option.id],
      }),
    ),
    { kind: "separator" },
    { kind: "heading", label: "Map colour" },
    {
      kind: "check",
      id: "tone-muted",
      label: "Muted, so the plan stands out",
      checked: chart.ui.mapTone === "muted",
      radio: true,
    },
    { kind: "check", id: "tone-natural", label: "Natural", checked: chart.ui.mapTone === "natural", radio: true },
  ]);

  function pickLayer(choice: string) {
    if (choice === "tone-muted") chart.setUi({ mapTone: "muted" });
    if (choice === "tone-natural") chart.setUi({ mapTone: "natural" });
    const layer = LAYER_OPTIONS.find((option) => option.id === choice);
    if (layer) toggleLayer(layer.id);
  }

  function openBattlePlan() {
    const first = battlePlans[0];
    if (first) chart.openPlan(first.id);
  }
</script>

<div class="plan-header-box">
  <div class="plan-header">
    <div class="plan-id">
      {#if plan}
        <h1 class="plan-title">
          <button type="button" class="title-button" title="Rename plan" onclick={() => startRename(plan.id)}>
            {plan.name}<span class="visually-hidden">, rename</span>
          </button>
        </h1>
        <button
          type="button"
          class="plan-setup"
          title="Change map, layout or side"
          aria-label={setupLabel}
          onclick={() => overlays.openMapPicker({ planId: plan.id })}
        >
          {#each setup as part, index (part)}
            {#if index > 0}<span class="sep" aria-hidden="true">·</span>{/if}
            <span>{part}</span>
          {/each}
          <ChartIcon name="chevronDown" size={14} />
        </button>
      {:else}
        <h1 class="plan-title"><span class="title-empty">No plan open</span></h1>
        <button type="button" class="plan-setup" onclick={() => overlays.openMapPicker({ planId: null })}>
          <span>Choose a map to start a plan</span>
          <ChartIcon name="chevronDown" size={14} />
        </button>
      {/if}
    </div>

    <div class="header-actions">
      {#if plan}
        {#if save.failed}
          <button type="button" class="save-failed" title="Your last change is not on disk yet" onclick={() => void chart.flush()}>
            Not saved, try again
          </button>
        {:else}
          <span class="saved" title="Plans save as you work">{save.text}</span>
        {/if}
      {/if}
      <span class="visually-hidden" aria-live="polite">{save.failed ? "Your plans could not be saved." : ""}</span>
      <ChartIconButton icon="undo" label="Undo" hint="Ctrl+Z" unavailable={!chart.canUndo} onclick={() => chart.undo()} />
      <ChartIconButton icon="redo" label="Redo" hint="Ctrl+Shift+Z" unavailable={!chart.canRedo} onclick={() => chart.redo()} />
      <span class="divider" aria-hidden="true"></span>
      <MenuButton icon="layers" label="Layers" entries={layerEntries} onpick={pickLayer} />
      <ChartIconButton icon="present" label="Present" hint="F" unavailable={!plan} onclick={() => setPresent(true)} />
      <ChartIconButton
        icon="share"
        label="Share"
        tip="Share and export"
        unavailable={!plan}
        onclick={() => overlays.openSheet("share")}
      />
      <span class="divider" aria-hidden="true"></span>
      <ChartIconButton icon="sidebarLeft" label="Plans panel" pressed={panels.library} onclick={() => togglePanel("library")} />
      <ChartIconButton icon="sidebarRight" label="Inspector" pressed={panels.inspector} onclick={() => togglePanel("inspector")} />
    </div>
  </div>

  {#if chart.loadError}
    <div class="notice" role="alert">
      <span class="tone danger"><ChartIcon name="attention" size={16} /></span>
      <span class="notice-text">{chart.loadError}</span>
      <Button variant="ghost" size="sm" onclick={() => chart.dismissLoadError()}>Dismiss</Button>
    </div>
  {/if}

  {#if battle}
    <div class="notice" role="status">
      <span class="tone info"><ChartIcon name="map" size={16} /></span>
      <span class="notice-text">
        In battle on <b>{battle.mapName}</b>, {battle.modeLabel}.
        {battlePlans.length
          ? `${countOf(battlePlans.length, "plan is", "plans are")} ready for this map.`
          : "No plan for this map yet."}
      </span>
      {#if !onBattleMap}
        {#if battlePlans.length}
          <Button size="sm" onclick={openBattlePlan}>Open plan</Button>
        {:else}
          <Button size="sm" onclick={() => overlays.openMapPicker({ planId: null })}>Plan this battle</Button>
        {/if}
      {/if}
      {#if onmonitor}
        <Button variant="ghost" size="sm" onclick={onmonitor}>Back to the monitor</Button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .plan-header-box {
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--bg);
  }

  .plan-header {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-4);
    height: var(--plan-header-height);
    padding: 0 var(--space-3) 0 var(--space-4);
    border-bottom: 1px solid var(--border);
    container-type: inline-size;
  }

  .plan-id {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: flex-start;
    justify-content: center;
    min-width: 0;
    white-space: nowrap;
  }

  .plan-title {
    min-width: 0;
    max-width: calc(100% + var(--space-1));
    margin: 0 0 0 calc(var(--space-1) * -1);
    overflow: hidden;
    font-family: var(--font-display);
    font-size: var(--fs-md);
    font-weight: var(--weight-strong);
    letter-spacing: var(--tracking-display);
    line-height: 1.3;
  }

  .title-button {
    max-width: 100%;
    overflow: hidden;
    padding: 0 var(--space-1);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: text;
  }

  .title-button:hover {
    background: var(--surface-hover);
  }

  .title-empty {
    padding: 0 var(--space-1);
    color: var(--text-muted);
  }

  .plan-setup {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
    max-width: 100%;
    margin-left: calc(var(--space-1) * -1);
    padding: 0 var(--space-1);
    overflow: hidden;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    line-height: 1.35;
    cursor: pointer;
  }

  .plan-setup span {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .plan-setup .sep {
    flex: none;
    color: var(--text-faint);
  }

  .plan-setup:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .header-actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-1);
  }

  .saved {
    margin-right: var(--space-2);
    color: var(--text-faint);
    font-size: var(--fs-xs);
    white-space: nowrap;
  }

  .save-failed {
    min-height: var(--target-min);
    margin-right: var(--space-2);
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--danger);
    font-size: var(--fs-xs);
    font-weight: var(--weight-medium);
    white-space: nowrap;
    cursor: pointer;
  }

  .save-failed:hover {
    background: var(--surface-hover);
  }

  .divider {
    width: 1px;
    height: 20px;
    margin: 0 var(--space-1);
    background: var(--border);
  }

  @container (max-width: 820px) {
    .saved,
    .divider {
      display: none;
    }
  }

  .notice {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: 0;
    padding: var(--space-2) var(--space-4);
    border-bottom: 1px solid var(--border);
    font-size: var(--fs-sm);
  }

  .tone {
    display: grid;
    flex: none;
  }

  .info {
    color: var(--info);
  }

  .danger {
    color: var(--danger);
  }

  .notice-text {
    flex: 1;
    min-width: 0;
  }

  .notice-text b {
    font-weight: var(--weight-strong);
  }
</style>
