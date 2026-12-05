<script lang="ts">
  import { tick } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import {
    createGroup,
    deleteGroup,
    deletePlan,
    duplicatePlan,
    movePlan,
    updateGroup,
    updatePlan,
  } from "../../lib/chart/actions";
  import { chrome, startRename, stopRename } from "../../lib/chart/chrome.svelte";
  import { overlays } from "../../lib/chart/overlays.svelte";
  import { libraryView, planMeta, plansOnMap, shiftedBefore } from "../../lib/chart/panels";
  import { chart } from "../../lib/chart/store.svelte";
  import type { Plan, PlanGroup } from "../../lib/chart/types";
  import Button from "../ui/Button.svelte";
  import ChartIcon from "./ChartIcon.svelte";
  import ChartIconButton from "./ChartIconButton.svelte";
  import MenuButton, { type MenuEntry } from "./MenuButton.svelte";

  const PLAN_NAME_LIMIT = 60;
  const GROUP_NAME_LIMIT = 40;
  const UNKNOWN_MAP = "Unknown map";

  const catalog = chart.catalog;
  let list: HTMLUListElement | undefined = $state();
  let dragging = $state<string | null>(null);
  let dropBefore = $state<string | null>(null);
  let dropInto = $state<string | null>(null);
  let cancelled = false;

  const mapName = (mapId: string): string => catalog.mapById(mapId)?.name ?? UNKNOWN_MAP;
  const query = $derived(chart.ui.query);
  const groups = $derived(libraryView(chart.library, query, mapName));
  const battle = $derived(chart.ui.battle);
  const battlePlans = $derived(battle ? plansOnMap(chart.library, battle.mapId) : []);

  function meta(plan: Plan): string {
    const map = catalog.mapById(plan.mapId);
    return planMeta(map?.name ?? UNKNOWN_MAP, catalog.modeOf(map, plan.modeId).label, plan.pageIds.length);
  }

  const homeOf = (planId: string): PlanGroup | undefined =>
    chart.library.groups.find((group) => group.planIds.includes(planId));

  function planEntries(plan: Plan): MenuEntry[] {
    const home = homeOf(plan.id);
    const order = home?.planIds ?? [];
    const others = chart.library.groups.filter((group) => !group.planIds.includes(plan.id));
    const moves: MenuEntry[] = others.length
      ? [
          { kind: "separator" },
          { kind: "heading", label: "Move to" },
          ...others.map((group): MenuEntry => ({ kind: "action", id: `move:${group.id}`, label: group.name, icon: "folder" })),
        ]
      : [];
    return [
      { kind: "action", id: "rename", label: "Rename", icon: "rename" },
      { kind: "action", id: "duplicate", label: "Duplicate plan", icon: "copy" },
      { kind: "action", id: "share", label: "Share and export", icon: "share" },
      { kind: "action", id: "up", label: "Move up", disabled: shiftedBefore(order, plan.id, -1) === undefined },
      { kind: "action", id: "down", label: "Move down", disabled: shiftedBefore(order, plan.id, 1) === undefined },
      ...moves,
      { kind: "separator" },
      { kind: "action", id: "delete", label: "Delete plan", icon: "trash", danger: true },
    ];
  }

  function shift(planId: string, delta: -1 | 1) {
    const home = homeOf(planId);
    const before = home ? shiftedBefore(home.planIds, planId, delta) : undefined;
    if (home && before !== undefined) movePlan(planId, home.id, before);
  }

  function pickPlan(plan: Plan, choice: string) {
    if (choice === "rename") startRename(plan.id);
    if (choice === "duplicate") duplicatePlan(plan.id);
    if (choice === "share") {
      chart.openPlan(plan.id);
      overlays.openSheet("share");
    }
    if (choice === "up") shift(plan.id, -1);
    if (choice === "down") shift(plan.id, 1);
    if (choice.startsWith("move:")) movePlan(plan.id, choice.slice("move:".length));
    if (choice === "delete") deletePlan(plan.id);
  }

  const GROUP_ENTRIES: readonly MenuEntry[] = [
    { kind: "action", id: "new", label: "New plan in this group", icon: "plus" },
    { kind: "action", id: "rename", label: "Rename group", icon: "rename" },
    { kind: "separator" },
    { kind: "action", id: "delete", label: "Remove group, keep its plans", icon: "trash", danger: true },
  ];

  function pickGroup(group: PlanGroup, choice: string) {
    if (choice === "new") overlays.openMapPicker({ planId: null });
    if (choice === "rename") startRename(group.id);
    if (choice === "delete") deleteGroup(group.id);
  }

  function newGroup() {
    startRename(createGroup("New group"));
  }

  const focusSelect: Attachment<HTMLInputElement> = (input) => {
    input.focus();
    input.select();
  };

  function renameKeys(event: KeyboardEvent & { currentTarget: EventTarget & HTMLInputElement }) {
    event.stopPropagation();
    if (event.key !== "Enter" && event.key !== "Escape") return;
    event.preventDefault();
    cancelled = event.key === "Escape";
    event.currentTarget.blur();
  }

  async function finishRename(event: FocusEvent & { currentTarget: EventTarget & HTMLInputElement }, id: string) {
    const value = event.currentTarget.value.trim();
    const keep = !cancelled && value !== "";
    const returning = event.relatedTarget === null;
    cancelled = false;
    const plan = chart.library.plans[id];
    const group = chart.library.groups.find((entry) => entry.id === id);
    if (keep && plan && value !== plan.name) updatePlan(id, { name: value });
    if (keep && group && value !== group.name) updateGroup(id, { name: value });
    stopRename();
    if (!returning) return;
    await tick();
    list?.querySelector<HTMLElement>(`[data-home="${id}"]`)?.focus();
  }

  function rowOf(event: DragEvent): string | null {
    const target = event.target;
    return target instanceof Element ? (target.closest<HTMLElement>("[data-plan]")?.dataset.plan ?? null) : null;
  }

  function dragStart(event: DragEvent, planId: string) {
    dragging = planId;
    event.dataTransfer?.setData("text/plain", planId);
    if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
  }

  function dragOver(event: DragEvent, groupId: string) {
    if (!dragging) return;
    event.preventDefault();
    const row = rowOf(event);
    dropBefore = row && row !== dragging ? row : null;
    dropInto = row ? null : groupId;
  }

  function drop(event: DragEvent, groupId: string) {
    const planId = dragging;
    if (!planId) return;
    event.preventDefault();
    const row = rowOf(event);
    if (row !== planId) movePlan(planId, groupId, row);
    endDrag();
  }

  function endDrag() {
    dragging = null;
    dropBefore = null;
    dropInto = null;
  }
</script>

{#snippet renameField(id: string, value: string, label: string, limit: number)}
  <input
    class="inline-input"
    {value}
    aria-label={label}
    maxlength={limit}
    spellcheck="false"
    {@attach focusSelect}
    onkeydown={renameKeys}
    onblur={(event) => finishRename(event, id)}
  />
{/snippet}

{#snippet planRow(plan: Plan, movable: boolean)}
  {#if movable && chrome.renaming === plan.id}
    <li class="plan-row editing">{@render renameField(plan.id, plan.name, "Plan name", PLAN_NAME_LIMIT)}</li>
  {:else}
    {@const current = plan.id === chart.ui.planId}
    <li
      class="plan-row"
      class:current
      class:dragging={dragging === plan.id}
      class:drop-before={dropBefore === plan.id}
      data-plan={movable ? plan.id : undefined}
      draggable={movable}
      ondragstart={(event) => movable && dragStart(event, plan.id)}
      ondragend={endDrag}
    >
      <button
        type="button"
        class="plan-open"
        data-home={plan.id}
        aria-current={current ? "page" : undefined}
        onclick={() => chart.openPlan(plan.id)}
      >
        <span class="plan-name">{plan.name}</span>
        <span class="plan-meta">{meta(plan)}</span>
      </button>
      <MenuButton
        icon="more"
        small
        class="row-menu"
        label="Options for {plan.name}"
        tip="Plan options"
        entries={planEntries(plan)}
        onpick={(choice) => pickPlan(plan, choice)}
      />
    </li>
  {/if}
{/snippet}

<div class="library-panel">
  <div class="panel-head">
    <h2 class="panel-title">Plans</h2>
    <ChartIconButton icon="plus" label="New plan" hint="Ctrl+N" onclick={() => overlays.openMapPicker({ planId: null })} />
  </div>

  <label class="search-field">
    <ChartIcon name="search" size={16} />
    <input
      type="search"
      placeholder="Search plans and maps"
      aria-label="Search plans and maps"
      value={query}
      oninput={(event) => chart.setUi({ query: event.currentTarget.value })}
    />
  </label>

  {#if battle}
    <section class="battle-plans" aria-label="For this battle">
      <h3 class="section-label">For this battle · {battle.mapName}</h3>
      {#if battlePlans.length}
        <ul class="plans">
          {#each battlePlans as plan (plan.id)}
            {@render planRow(plan, false)}
          {/each}
        </ul>
      {:else}
        <p class="battle-empty">No plans for this map yet.</p>
        <Button size="sm" onclick={() => overlays.openMapPicker({ planId: null })}>
          <ChartIcon name="plus" size={14} />Plan this battle
        </Button>
      {/if}
    </section>
  {/if}

  <ul class="groups" bind:this={list}>
    {#each groups as view (view.group.id)}
      {@const group = view.group}
      <li
        class="group"
        class:drop-into={dropInto === group.id}
        ondragover={(event) => dragOver(event, group.id)}
        ondrop={(event) => drop(event, group.id)}
      >
        <div class="group-head">
          {#if chrome.renaming === group.id}
            {@render renameField(group.id, group.name, "Group name", GROUP_NAME_LIMIT)}
          {:else}
            <button
              type="button"
              class="disclosure"
              data-home={group.id}
              aria-expanded={view.open}
              onclick={() => updateGroup(group.id, { collapsed: !group.collapsed }, false)}
            >
              <ChartIcon name="chevron" size={14} />
              <span class="group-name">{group.name}</span>
              <span class="group-count num">
                {group.planIds.length}<span class="visually-hidden">{group.planIds.length === 1 ? " plan" : " plans"}</span>
              </span>
            </button>
            <MenuButton
              icon="more"
              small
              class="row-menu"
              label="Options for {group.name}"
              tip="Group options"
              entries={GROUP_ENTRIES}
              onpick={(choice) => pickGroup(group, choice)}
            />
          {/if}
        </div>
        {#if view.open}
          <ul class="plans">
            {#each view.plans as plan (plan.id)}
              {@render planRow(plan, true)}
            {:else}
              <li class="group-empty">Drag a plan here, or use New plan.</li>
            {/each}
          </ul>
        {/if}
      </li>
    {:else}
      <li class="group-empty">No plan or map matches “{query.trim()}”.</li>
    {/each}
  </ul>

  <div class="panel-foot">
    <Button variant="ghost" size="sm" onclick={newGroup}><ChartIcon name="group" size={16} />New group</Button>
    <Button variant="ghost" size="sm" onclick={() => overlays.openSheet("share")}>
      <ChartIcon name="enter" size={16} />Open a code
    </Button>
  </div>
</div>

<style>
  .library-panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    overflow: hidden auto;
    background: var(--bg);
  }

  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-3) var(--space-3) var(--space-2) var(--space-4);
  }

  .panel-title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: var(--weight-strong);
  }

  .search-field {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 30px;
    margin: 0 var(--space-3) var(--space-3);
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    color: var(--text-muted);
  }

  .search-field:focus-within {
    border-color: transparent;
    outline: 2px solid var(--focus);
    outline-offset: -1px;
  }

  .search-field input {
    flex: 1;
    min-width: 0;
    min-height: 28px;
    border: 0;
    outline: 0;
    background: none;
    color: var(--text);
    font-size: var(--fs-sm);
  }

  .battle-plans {
    padding: 0 var(--space-2) var(--space-3);
  }

  .section-label {
    margin: 0 var(--space-2) var(--space-1);
    color: var(--info);
    font-size: var(--fs-xs);
    font-weight: var(--weight-medium);
  }

  .battle-empty {
    margin: 0 var(--space-2) var(--space-2);
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .battle-plans > :global(.button) {
    margin-left: var(--space-2);
  }

  .groups,
  .plans {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .groups {
    flex: 1;
  }

  .group {
    padding: var(--space-1) 0;
    border-top: 1px solid var(--border);
  }

  .drop-into {
    background: color-mix(in srgb, var(--focus) 10%, transparent);
  }

  .group-head {
    display: flex;
    align-items: center;
    padding: 0 var(--space-2);
  }

  .group-head .inline-input {
    margin: 2px var(--space-1);
  }

  .disclosure {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    min-height: 30px;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    font-weight: var(--weight-medium);
    text-align: left;
    cursor: pointer;
  }

  .disclosure:hover {
    color: var(--text);
  }

  .disclosure > :global(svg) {
    transition: rotate var(--duration-fast) var(--ease-out);
  }

  .disclosure[aria-expanded="true"] > :global(svg) {
    rotate: 90deg;
  }

  .group-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .group-count {
    margin-left: auto;
    color: var(--text-faint);
  }

  .library-panel :global(.row-menu) {
    opacity: 0;
  }

  .group-head:hover :global(.row-menu),
  .plan-row:hover :global(.row-menu),
  .library-panel :global(.row-menu:focus-visible),
  .library-panel :global(.row-menu[aria-expanded="true"]) {
    opacity: 1;
  }

  .plan-row {
    position: relative;
    display: flex;
    align-items: center;
    margin: 0 var(--space-2);
    border-radius: var(--radius-md);
  }

  .plan-row:hover,
  .current {
    background: var(--surface-hover);
  }

  .editing {
    padding: 2px var(--space-1);
  }

  .dragging {
    opacity: 0.45;
  }

  .drop-before::before {
    position: absolute;
    top: -1px;
    right: var(--space-2);
    left: var(--space-2);
    height: 2px;
    border-radius: 1px;
    background: var(--focus);
    content: "";
  }

  .plan-open {
    display: grid;
    flex: 1;
    min-width: 0;
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-5);
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }

  .plan-open:focus-visible {
    outline-offset: -2px;
  }

  .plan-name {
    overflow: hidden;
    font-size: var(--fs-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .current .plan-name {
    font-weight: var(--weight-strong);
  }

  .plan-meta {
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .group-empty {
    padding: var(--space-2) var(--space-4) var(--space-2) var(--space-6);
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  .inline-input {
    width: 100%;
    min-height: 28px;
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg);
    color: var(--text);
    font-size: var(--fs-sm);
  }

  .inline-input:focus {
    border-color: transparent;
    outline: 2px solid var(--focus);
    outline-offset: -1px;
  }

  .panel-foot {
    display: flex;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-3);
    border-top: 1px solid var(--border);
  }
</style>
