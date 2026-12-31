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
  import { MAX_SHARED_PLANS } from "../../lib/chart/share";
  import {
    inListOrder,
    libraryView,
    pickedRange,
    planDrop,
    planMeta,
    plansOnMap,
    pointRect,
    shiftedBefore,
    toggledPick,
    topLevelView,
    type DropSpot,
    type Rect,
  } from "../../lib/chart/panels";
  import { chart } from "../../lib/chart/store.svelte";
  import type { Plan, PlanGroup } from "../../lib/chart/types";
  import Button from "../ui/Button.svelte";
  import ChartIcon from "./ChartIcon.svelte";
  import ChartIconButton from "./ChartIconButton.svelte";
  import MenuPopover, { type MenuEntry } from "./MenuPopover.svelte";

  type RowPlace = "battle" | "tree";

  interface RowMenu {
    key: string;
    label: string;
    entries: readonly MenuEntry[];
    anchor: Rect;
    home: HTMLElement;
    pick: (choice: string) => void;
  }

  type MenuOpener = (home: HTMLElement, anchor: Rect) => RowMenu;

  const PLAN_NAME_LIMIT = 60;
  const GROUP_NAME_LIMIT = 40;
  const UNKNOWN_MAP = "Unknown map";
  const TOP_LEVEL_CHOICE = "top";

  const catalog = chart.catalog;
  let list: HTMLUListElement | undefined = $state();
  let battleList: HTMLUListElement | undefined = $state();
  let dragging = $state<string | null>(null);
  let drop = $state.raw<DropSpot | null>(null);
  let menu = $state.raw<RowMenu | null>(null);
  let pickedIds = $state.raw<readonly string[]>([]);
  let anchor: string | null = null;
  let cancelled = false;

  const homeOf = (planId: string): PlanGroup | undefined =>
    chart.library.groups.find((group) => group.planIds.includes(planId));

  const mapName = (mapId: string): string => catalog.mapById(mapId)?.name ?? UNKNOWN_MAP;
  const query = $derived(chart.ui.query);
  const groups = $derived(libraryView(chart.library, query, mapName));
  const topLevel = $derived(topLevelView(chart.library, query, mapName));
  const battle = $derived(chart.ui.battle);
  const battlePlans = $derived(battle ? plansOnMap(chart.library, battle.mapId) : []);
  const leaving = $derived(dragging !== null && homeOf(dragging) !== undefined);
  const picked = $derived(pickedIds.filter((id) => chart.library.plans[id] !== undefined));
  const treeOrder = $derived([...groups.flatMap((view) => (view.open ? view.plans : [])), ...topLevel].map((plan) => plan.id));
  const battleOrder = $derived(battlePlans.map((plan) => plan.id));
  const orderOf = (place: RowPlace): readonly string[] => (place === "tree" ? treeOrder : battleOrder);
  const pickCount = (count: number): string => `${count} ${count === 1 ? "plan" : "plans"}`;

  function openSeed(place: RowPlace): string | null {
    const current = chart.ui.planId;
    return current && orderOf(place).includes(current) ? current : null;
  }

  function clickPlan(event: MouseEvent, plan: Plan, place: RowPlace) {
    if (event.shiftKey) {
      pickedIds = pickedRange(orderOf(place), anchor ?? openSeed(place), plan.id);
      return;
    }
    if (event.ctrlKey || event.metaKey) {
      togglePick(plan, place);
      return;
    }
    pickedIds = [];
    anchor = plan.id;
    chart.openPlan(plan.id);
  }

  function togglePick(plan: Plan, place: RowPlace) {
    pickedIds = toggledPick(picked, plan.id, openSeed(place));
    anchor = plan.id;
  }

  function planKeys(event: KeyboardEvent & { currentTarget: EventTarget & HTMLElement }, plan: Plan, place: RowPlace) {
    if (event.key === " " && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      togglePick(plan, place);
      return;
    }
    if (event.key === "Escape" && picked.length) {
      event.preventDefault();
      pickedIds = [];
      return;
    }
    menuFromKeys(event, planMenu(plan, place));
  }

  function meta(plan: Plan): string {
    const map = catalog.mapById(plan.mapId);
    return planMeta(map?.name ?? UNKNOWN_MAP, catalog.modeOf(map, plan.modeId).label, plan.pageIds.length);
  }

  const planKey = (plan: Plan, place: RowPlace): string => `${place}:${plan.id}`;
  const groupKey = (group: PlanGroup): string => `group:${group.id}`;

  function planEntries(plan: Plan): MenuEntry[] {
    const home = homeOf(plan.id);
    const others = chart.library.groups.filter((group) => !group.planIds.includes(plan.id));
    const outOfGroup: MenuEntry[] = home ? [{ kind: "action", id: TOP_LEVEL_CHOICE, label: "Top level" }] : [];
    const destinations: MenuEntry[] = [
      ...outOfGroup,
      ...others.map((group): MenuEntry => ({ kind: "action", id: `move:${group.id}`, label: group.name, icon: "folder" })),
    ];
    const moves: MenuEntry[] = destinations.length
      ? [{ kind: "separator" }, { kind: "heading", label: "Move to" }, ...destinations]
      : [];
    const ordering: MenuEntry[] = home
      ? [
          { kind: "action", id: "up", label: "Move up", disabled: shiftedBefore(home.planIds, plan.id, -1) === undefined },
          { kind: "action", id: "down", label: "Move down", disabled: shiftedBefore(home.planIds, plan.id, 1) === undefined },
        ]
      : [];
    return [
      { kind: "action", id: "rename", label: "Rename", icon: "rename" },
      { kind: "action", id: "duplicate", label: "Duplicate plan", icon: "copy" },
      { kind: "action", id: "share", label: "Share and export", icon: "share" },
      ...ordering,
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

  async function refocus(home: HTMLElement, id: string, place: RowPlace) {
    await tick();
    const active = document.activeElement;
    if (active !== null && active !== document.body) return;
    const scope = place === "tree" ? list : battleList;
    const row = home.isConnected ? home : scope?.querySelector<HTMLElement>(`[data-home="${id}"]`);
    row?.focus();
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
    if (choice === TOP_LEVEL_CHOICE) movePlan(plan.id, null);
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

  function pickedEntries(count: number): MenuEntry[] {
    return [
      count > MAX_SHARED_PLANS
        ? { kind: "action", id: "export", label: `Export at most ${MAX_SHARED_PLANS} plans at a time`, icon: "share", disabled: true }
        : { kind: "action", id: "export", label: `Export ${pickCount(count)}`, icon: "share" },
      { kind: "separator" },
      { kind: "action", id: "clear", label: "Clear the selection", icon: "close" },
    ];
  }

  function pickPicked(choice: string, place: RowPlace) {
    if (choice === "export") overlays.exportPlans(inListOrder(orderOf(place), picked));
    pickedIds = [];
  }

  const pickedMenu =
    (plan: Plan, place: RowPlace): MenuOpener =>
    (home, anchor) => ({
      key: planKey(plan, place),
      label: `Options for ${pickCount(picked.length)}`,
      entries: pickedEntries(picked.length),
      anchor,
      home,
      pick: (choice) => pickPicked(choice, place),
    });

  const planMenu =
    (plan: Plan, place: RowPlace): MenuOpener =>
    (home, anchor) => {
      if (picked.length > 1 && picked.includes(plan.id)) return pickedMenu(plan, place)(home, anchor);
      pickedIds = [];
      return singleMenu(plan, place)(home, anchor);
    };

  const singleMenu =
    (plan: Plan, place: RowPlace): MenuOpener =>
    (home, anchor) => ({
      key: planKey(plan, place),
      label: `Options for ${plan.name}`,
      entries: planEntries(plan),
      anchor,
      home,
      pick: (choice) => {
        pickPlan(plan, choice);
        void refocus(home, plan.id, place);
      },
    });

  const groupMenu =
    (group: PlanGroup): MenuOpener =>
    (home, anchor) => ({
      key: groupKey(group),
      label: `Options for ${group.name}`,
      entries: GROUP_ENTRIES,
      anchor,
      home,
      pick: (choice) => pickGroup(group, choice),
    });

  const isMenuKey = (event: KeyboardEvent): boolean =>
    event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey);

  function menuAtPointer(event: MouseEvent, home: HTMLElement | null, open: MenuOpener) {
    if (!home) return;
    event.preventDefault();
    menu = open(home, pointRect(event.clientX, event.clientY));
  }

  function menuFromKeys(event: KeyboardEvent & { currentTarget: EventTarget & HTMLElement }, open: MenuOpener) {
    if (!isMenuKey(event)) return;
    event.preventDefault();
    menu = open(event.currentTarget, event.currentTarget.getBoundingClientRect());
  }

  function planContext(event: MouseEvent & { currentTarget: EventTarget & HTMLElement }, plan: Plan, place: RowPlace) {
    menuAtPointer(event, event.currentTarget.querySelector<HTMLElement>("[data-home]"), planMenu(plan, place));
  }

  function groupContext(event: MouseEvent, group: PlanGroup) {
    const head = event.target instanceof Element ? event.target.closest(".group-head") : null;
    menuAtPointer(event, head?.querySelector<HTMLElement>("[data-home]") ?? null, groupMenu(group));
  }

  function closeMenu(returnFocus: boolean) {
    const home = menu?.home;
    menu = null;
    if (returnFocus) home?.focus();
  }

  const isOpen = (key: string): boolean => menu?.key === key && menu.home.isConnected;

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

  function spotOf(event: DragEvent): DropSpot {
    const target = event.target instanceof Element ? event.target : null;
    const groupId = target?.closest<HTMLElement>("[data-group]")?.dataset.group ?? null;
    const beforeId = groupId === null ? null : (target?.closest<HTMLElement>("[data-plan]")?.dataset.plan ?? null);
    return { groupId, beforeId };
  }

  function dragStart(event: DragEvent, planId: string) {
    dragging = planId;
    event.dataTransfer?.setData("text/plain", planId);
    if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
  }

  function dragOver(event: DragEvent) {
    if (!dragging) return;
    drop = planDrop(chart.library, dragging, spotOf(event));
    if (drop) event.preventDefault();
  }

  function dragLeave(event: DragEvent) {
    const next = event.relatedTarget;
    if (!(next instanceof Node && list?.contains(next))) drop = null;
  }

  function dropPlan(event: DragEvent) {
    const planId = dragging;
    const spot = planId ? planDrop(chart.library, planId, spotOf(event)) : null;
    if (planId && spot) {
      event.preventDefault();
      movePlan(planId, spot.groupId, spot.beforeId);
    }
    endDrag();
  }

  function endDrag() {
    dragging = null;
    drop = null;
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

{#snippet rowMenu(key: string)}
  {#if menu?.key === key && menu.home.isConnected}
    <MenuPopover label={menu.label} entries={menu.entries} anchor={menu.anchor} onpick={menu.pick} onclose={closeMenu} />
  {/if}
{/snippet}

{#snippet planRow(plan: Plan, place: RowPlace)}
  {const movable = $derived(place === "tree")}
  {#if movable && chrome.renaming === plan.id}
    <li class="plan-row editing">{@render renameField(plan.id, plan.name, "Plan name", PLAN_NAME_LIMIT)}</li>
  {:else}
    {const current = $derived(plan.id === chart.ui.planId)}
    {const key = $derived(planKey(plan, place))}
    {const menuOpen = $derived(isOpen(key))}
    {const isPicked = $derived(picked.length > 1 && picked.includes(plan.id))}
    <li
      class="plan-row"
      class:picked={isPicked}
      class:current
      class:menu-open={menuOpen}
      class:dragging={dragging === plan.id}
      class:drop-before={movable && drop?.beforeId === plan.id}
      data-plan={movable ? plan.id : undefined}
      draggable={movable && !menuOpen}
      ondragstart={(event) => movable && dragStart(event, plan.id)}
      ondragend={endDrag}
      oncontextmenu={(event) => planContext(event, plan, place)}
    >
      <button
        type="button"
        class="plan-open"
        data-home={plan.id}
        aria-current={current ? "page" : undefined}
        title="Ctrl+click or Shift+click to pick several plans, then right-click to export them"
        onclick={(event) => clickPlan(event, plan, place)}
        onkeydown={(event) => planKeys(event, plan, place)}
      >
        <span class="plan-name">{plan.name}{#if isPicked}<span class="visually-hidden">, picked</span>{/if}</span>
        <span class="plan-meta">{meta(plan)}</span>
      </button>
      {@render rowMenu(key)}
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
        <ul class="plans" bind:this={battleList}>
          {#each battlePlans as plan (plan.id)}
            {@render planRow(plan, "battle")}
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

  <ul class="groups" bind:this={list} ondragover={dragOver} ondragleave={dragLeave} ondrop={dropPlan}>
    {#each groups as view (view.group.id)}
      {const group = $derived(view.group)}
      {const key = $derived(groupKey(group))}
      <li
        class="group"
        class:drop-into={drop?.groupId === group.id && drop.beforeId === null}
        data-group={group.id}
        oncontextmenu={(event) => groupContext(event, group)}
      >
        <div class="group-head" class:menu-open={isOpen(key)}>
          {#if chrome.renaming === group.id}
            {@render renameField(group.id, group.name, "Group name", GROUP_NAME_LIMIT)}
          {:else}
            <button
              type="button"
              class="disclosure"
              data-home={group.id}
              aria-expanded={view.open}
              onclick={() => updateGroup(group.id, { collapsed: !group.collapsed }, false)}
              onkeydown={(event) => menuFromKeys(event, groupMenu(group))}
            >
              <ChartIcon name="chevron" size={14} />
              <span class="group-name">{group.name}</span>
              <span class="group-count num">
                {group.planIds.length}<span class="visually-hidden">{group.planIds.length === 1 ? " plan" : " plans"}</span>
              </span>
            </button>
            {@render rowMenu(key)}
          {/if}
        </div>
        {#if view.open}
          <ul class="plans">
            {#each view.plans as plan (plan.id)}
              {@render planRow(plan, "tree")}
            {:else}
              <li class="group-empty">Drag a plan here, or use New plan.</li>
            {/each}
          </ul>
        {/if}
      </li>
    {/each}
    {#if topLevel.length}
      <li class="top-level">
        <ul class="plans">
          {#each topLevel as plan (plan.id)}
            {@render planRow(plan, "tree")}
          {/each}
        </ul>
      </li>
    {/if}
    {#if !groups.length && !topLevel.length}
      <li class="group-empty">No plan or map matches “{query.trim()}”.</li>
    {/if}
    {#if leaving}
      <li class="top-drop" class:drop-into={drop?.groupId === null}>Drop here to move it to the top level</li>
    {/if}
  </ul>

  <div class="panel-foot">
    <Button variant="ghost" size="sm" onclick={newGroup}><ChartIcon name="group" size={16} />New group</Button>
    <Button variant="ghost" size="sm" onclick={() => overlays.openSheet("open")}>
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

  .group,
  .top-level {
    padding: var(--space-1) 0;
    border-top: 1px solid var(--border);
  }

  .top-drop {
    padding: var(--space-2) var(--space-4) var(--space-2) var(--space-6);
    border-top: 1px solid var(--border);
    color: var(--text-muted);
    font-size: var(--fs-xs);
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

  .menu-open > .disclosure {
    color: var(--text);
  }

  .plan-row {
    position: relative;
    display: flex;
    align-items: center;
    margin: 0 var(--space-2);
    border-radius: var(--radius-md);
  }

  .plan-row:hover,
  .plan-row.menu-open,
  .current {
    background: var(--surface-hover);
  }

  .plan-row.picked,
  .plan-row.picked:hover,
  .plan-row.picked.menu-open,
  .plan-row.picked.current {
    background: var(--accent);
  }

  .plan-row.picked:hover {
    background: var(--accent-strong);
  }

  .plan-row.picked .plan-open,
  .plan-row.picked .plan-name {
    color: var(--accent-contrast);
  }

  .plan-row.picked .plan-meta {
    color: color-mix(in srgb, var(--accent-contrast) 72%, var(--accent));
  }

  .plan-row.picked .plan-open:focus-visible {
    outline-color: var(--accent-contrast);
  }

  .plan-row.picked:has(+ .plan-row.picked) {
    border-bottom-right-radius: 0;
    border-bottom-left-radius: 0;
  }

  .plan-row.picked + .plan-row.picked {
    border-top-left-radius: 0;
    border-top-right-radius: 0;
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
