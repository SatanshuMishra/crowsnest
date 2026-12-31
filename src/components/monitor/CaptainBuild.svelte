<script lang="ts" module>
  import { backend } from "../../lib/backend";
  import {
    buildFor,
    cacheByKey,
    captainView,
    FAILED_LOADOUT,
    impactsFor,
    type CaptainView,
    type LoadoutView,
  } from "../../lib/captain";
  import type { CaptainReport, ShipClass } from "../../lib/types";

  const loadCatalog = cacheByKey((build: number) => backend.skillCatalog(build));

  async function readCaptain(battleId: string, playerName: string, shipClass: ShipClass): Promise<CaptainView | null> {
    let report: CaptainReport;
    try {
      report = await backend.captainReport();
    } catch (error) {
      return { kind: "failed", reason: String(error) };
    }
    const build = buildFor(report, battleId, playerName);
    if (!build) {
      return null;
    }
    if (build.kind !== "learned") {
      return captainView(build, shipClass, null);
    }
    try {
      return captainView(build, shipClass, await loadCatalog(report.build));
    } catch (error) {
      return { kind: "failed", reason: String(error) };
    }
  }

  async function readImpacts(battleId: string, playerName: string): Promise<LoadoutView> {
    try {
      return impactsFor(await backend.captainImpacts(), battleId, playerName);
    } catch {
      return FAILED_LOADOUT;
    }
  }
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import Icon from "../ui/Icon.svelte";
  import SkillCard from "./SkillCard.svelte";
  import {
    cardFor,
    fittedLabel,
    flatNeighbour,
    flatTabStop,
    flownLabel,
    gridColumns,
    LOADING_LOADOUT,
    LOADING_VIEW,
    neighbour,
    pointsLabel,
    pointsSpent,
    SKILL_COSTS,
    skillInitials,
    skillLabel,
    skillRows,
    skillTileKey,
    spentLabel,
    tabStop,
    type LoadoutTile,
  } from "../../lib/captain";
  import { shipClassBadge } from "../../lib/format";
  import type { Player, SkillSlot } from "../../lib/types";

  type ItemGroup = "upgrades" | "signals";

  interface Props {
    player: Player;
    battleId: string | null;
    active: boolean;
  }

  interface Shown {
    key: string;
    view: CaptainView;
  }

  interface ShownLoadout {
    key: string;
    loadout: LoadoutView;
  }

  interface TileRef {
    key: string;
    tile: string;
  }

  interface OpenTile extends TileRef {
    anchor: HTMLElement;
  }

  let { player, battleId, active }: Props = $props();
  const id = $props.id();
  const cardId = `${id}-card`;

  const SKELETON_SLOTS: readonly number[] = [1, 2, 3, 4, 5, 6];
  const NO_ITEM_FOCUS: Readonly<Record<ItemGroup, number | null>> = { upgrades: null, signals: null };

  interface FocusedItems extends Record<ItemGroup, number | null> {
    key: string;
  }

  const name = $derived(player.name);
  const shipClass = $derived<ShipClass>(player.ship?.class ?? "unknown");
  const className = $derived(shipClassBadge(shipClass)?.name ?? null);
  const key = $derived(`${battleId ?? ""}/${shipClass}/${name}`);

  let shown = $state.raw<Shown | null>(null);
  let shownLoadout = $state.raw<ShownLoadout | null>(null);
  let root = $state<HTMLElement>();
  let focused = $state<number | null>(null);
  let focusedItems = $state.raw<FocusedItems | null>(null);
  let pinned = $state.raw<TileRef | null>(null);
  let open = $state.raw<OpenTile | null>(null);
  let hovered: string | null = null;

  const view = $derived(shown?.key === key ? shown.view : LOADING_VIEW);
  const loadout = $derived(shownLoadout?.key === key ? shownLoadout.loadout : LOADING_LOADOUT);
  const itemFocus = $derived(focusedItems?.key === key ? focusedItems : NO_ITEM_FOCUS);
  const learned = $derived(view.kind === "learned" ? view : null);
  const learnedIds = $derived(new Set(learned?.learned.map((skill) => skill.id) ?? []));
  const rows = $derived(learned ? skillRows(learned.grid) : []);
  const columns = $derived(learned ? gridColumns(learned.grid) : SKELETON_SLOTS.length);
  const skeleton = $derived(Array.from({ length: columns }, (_, slot) => slot));
  const spent = $derived(learned ? pointsSpent(learned.learned) : 0);
  const hasSkills = $derived(learned !== null && learned.learned.length > 0);
  const stop = $derived(tabStop(rows, focused));
  const pinnedTile = $derived(pinned?.key === key ? pinned.tile : null);
  const card = $derived.by(() => {
    const current = open?.key === key ? open : null;
    const content = current ? cardFor(current.tile, learned?.grid.skills ?? [], learnedIds, loadout) : null;
    return current && content ? { tile: current.tile, anchor: current.anchor, content } : null;
  });

  $effect(() => {
    if (!active || battleId === null || className === null) {
      return;
    }
    const current = key;
    const battle = battleId;
    const playerName = name;
    const playerClass = shipClass;
    if (untrack(() => shown?.key === current && shown.view.kind === "learned")) {
      return;
    }
    let stopped = false;
    void readCaptain(battle, playerName, playerClass).then((read) => {
      if (!stopped && read) {
        shown = { key: current, view: read };
      }
    });
    return () => {
      stopped = true;
    };
  });

  $effect(() => {
    if (!active || battleId === null || className === null) {
      return;
    }
    const current = key;
    const battle = battleId;
    const playerName = name;
    if (untrack(() => shownLoadout?.key === current && shownLoadout.loadout.kind === "loaded")) {
      return;
    }
    let stopped = false;
    void readImpacts(battle, playerName).then((read) => {
      if (!stopped) {
        shownLoadout = { key: current, loadout: read };
      }
    });
    return () => {
      stopped = true;
    };
  });

  function tileFor(tile: string): HTMLElement | null {
    return root?.querySelector<HTMLElement>(`[data-tile="${tile}"]`) ?? null;
  }

  function groupOf(node: EventTarget | null): HTMLElement | null {
    const group = node instanceof Element ? node.closest<HTMLElement>("[data-group]") : null;
    return group && root?.contains(group) ? group : null;
  }

  function focusedTile(): string | null {
    const element = document.activeElement;
    return element instanceof HTMLElement && groupOf(element) ? (element.dataset.tile ?? null) : null;
  }

  function show(tile: string) {
    const anchor = tileFor(tile);
    open = anchor ? { key, tile, anchor } : null;
  }

  function restore() {
    const holder = hovered ?? pinnedTile ?? focusedTile();
    if (holder === null) {
      open = null;
    } else {
      show(holder);
    }
  }

  function onTilePointerEnter(tile: string) {
    hovered = tile;
    show(tile);
  }

  function onGroupPointerLeave() {
    hovered = null;
    restore();
  }

  function dismiss() {
    pinned = null;
    open = null;
  }

  function toggle(tile: string) {
    pinned = pinnedTile === tile ? null : { key, tile };
    show(tile);
  }

  function onSkillFocus(skillId: number) {
    focused = skillId;
    show(skillTileKey(skillId));
  }

  function onSkillClick(skillId: number) {
    focused = skillId;
    toggle(skillTileKey(skillId));
  }

  function onSkillKeydown(event: KeyboardEvent, skill: SkillSlot) {
    const next = neighbour(rows, skill, event.key);
    if (!next) {
      return;
    }
    event.preventDefault();
    tileFor(skillTileKey(next.id))?.focus();
  }

  function rememberItem(group: ItemGroup, index: number) {
    focusedItems = { ...itemFocus, key, [group]: index };
  }

  function onItemFocus(group: ItemGroup, index: number, tile: string) {
    rememberItem(group, index);
    show(tile);
  }

  function onItemClick(group: ItemGroup, index: number, tile: string) {
    rememberItem(group, index);
    toggle(tile);
  }

  function onItemKeydown(event: KeyboardEvent, tiles: readonly LoadoutTile[], index: number) {
    const next = flatNeighbour(index, tiles.length, columns, event.key);
    const target = next === null ? undefined : tiles[next];
    if (!target) {
      return;
    }
    event.preventDefault();
    tileFor(target.key)?.focus();
  }

  function onGroupFocusout(event: FocusEvent & { currentTarget: HTMLElement }) {
    if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
      restore();
    }
  }

  function onWindowKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && card) {
      event.preventDefault();
      dismiss();
    }
  }

  function onWindowClick(event: MouseEvent) {
    if (card && !groupOf(event.target)) {
      dismiss();
    }
  }
</script>

<svelte:window onkeydowncapture={onWindowKeydown} onclick={onWindowClick} />

{#snippet skeletonRow()}
  <div class="grid" aria-hidden="true" style:--columns={columns}>
    <div class="row">
      <span class="cost-label"></span>
      <div class="tiles">
        {#each skeleton as slot (slot)}
          <span class="tile skeleton"></span>
        {/each}
      </div>
    </div>
  </div>
{/snippet}

{#snippet itemGrid(group: ItemGroup, tiles: readonly LoadoutTile[])}
  {const itemStop = $derived(flatTabStop(tiles.length, itemFocus[group]))}
  <div
    class="grid"
    role="group"
    aria-labelledby="{id}-{group}"
    style:--columns={columns}
    data-group={group}
    onpointerleave={onGroupPointerLeave}
    onfocusout={onGroupFocusout}
  >
    <div class="row">
      <span class="cost-label" aria-hidden="true"></span>
      <div class="tiles">
        {#each tiles as tile, index (tile.key)}
          {const isOpen = $derived(card?.tile === tile.key)}
          <button
            type="button"
            class="tile"
            class:fitted={group === "upgrades" && tile.item !== null}
            class:empty={tile.item === null}
            class:flag={group === "signals"}
            class:open={isOpen}
            data-tile={tile.key}
            tabindex={index === itemStop ? 0 : -1}
            aria-label={tile.label}
            aria-describedby={isOpen ? cardId : undefined}
            onpointerenter={() => onTilePointerEnter(tile.key)}
            onfocus={() => onItemFocus(group, index, tile.key)}
            onclick={() => onItemClick(group, index, tile.key)}
            onkeydown={(event) => onItemKeydown(event, tiles, index)}
          >
            {#if tile.item && tile.icon}
              <img class="picture" src={tile.icon} alt="" draggable="false" />
            {:else if tile.item}
              <span class="initials" aria-hidden="true">{skillInitials(tile.item.name)}</span>
            {/if}
          </button>
        {/each}
      </div>
    </div>
  </div>
{/snippet}

<div class="captain" bind:this={root}>
  <div class="status" role="status" aria-atomic="true">
    {#if className === null}
      <p class="state">Crowsnest cannot show a captain’s skills for an unknown ship.</p>
    {:else if view.kind === "loading" || hasSkills}
      <p class="caption" id="{id}-caption">
        <span>{className} skills</span>
        {#if learned}
          <span class="points num">{spentLabel(spent)}</span>
        {:else}
          <span class="visually-hidden">, loading</span>
        {/if}
      </p>
    {:else if view.kind === "learned"}
      <p class="state">This captain has no {className.toLowerCase()} skills yet.</p>
    {:else if view.kind === "unknown"}
      <p class="state">Crowsnest could not find this captain in the battle’s replay.</p>
    {:else if view.kind === "noGrid"}
      <p class="state">The game’s files list no {className.toLowerCase()} skills, so this captain’s skills cannot be shown.</p>
    {:else if view.kind === "failed"}
      <p class="state with-icon error">
        <Icon name="error" />
        <span>{view.reason}</span>
      </p>
    {/if}
  </div>

  {#if className !== null && view.kind === "loading"}
    <div class="grid" aria-hidden="true" style:--columns={columns}>
      {#each SKILL_COSTS as cost (cost)}
        <div class="row">
          <span class="cost-label num">{cost}</span>
          <div class="tiles">
            {#each SKELETON_SLOTS as slot (slot)}
              <span class="tile skeleton"></span>
            {/each}
          </div>
        </div>
      {/each}
    </div>
  {:else if learned && hasSkills}
    <div
      class="grid"
      role="group"
      aria-labelledby="{id}-caption"
      style:--columns={columns}
      data-group="skills"
      onpointerleave={onGroupPointerLeave}
      onfocusout={onGroupFocusout}
    >
      {#each rows as row (row.cost)}
        <div class="row">
          <span class="cost-label num" aria-hidden="true">{row.cost}</span>
          <div class="tiles" role="group" aria-label={pointsLabel(row.cost)}>
            {#each row.skills as skill (skill.id)}
              {const tile = $derived(skillTileKey(skill.id))}
              {const isLearned = $derived(learnedIds.has(skill.id))}
              {const isOpen = $derived(card?.tile === tile)}
              <button
                type="button"
                class="tile"
                class:learned={isLearned}
                class:open={isOpen}
                style:grid-column={String(skill.column)}
                data-tile={tile}
                tabindex={skill.id === stop ? 0 : -1}
                aria-label={skillLabel(skill, isLearned)}
                aria-describedby={isOpen ? cardId : undefined}
                onpointerenter={() => onTilePointerEnter(tile)}
                onfocus={() => onSkillFocus(skill.id)}
                onclick={() => onSkillClick(skill.id)}
                onkeydown={(event) => onSkillKeydown(event, skill)}
              >
                {#if skill.icon}
                  <span class="glyph" style:mask-image={`url("${skill.icon}")`} aria-hidden="true"></span>
                {:else}
                  <span class="initials" aria-hidden="true">{skillInitials(skill.name)}</span>
                {/if}
              </button>
            {/each}
          </div>
        </div>
      {/each}
    </div>
  {/if}

  {#if className !== null && loadout.kind !== "absent"}
    {#if loadout.kind !== "loaded" || loadout.upgrades.length > 0}
      <div class="block">
        <div class="status" role="status" aria-atomic="true">
          {#if loadout.kind === "failed"}
            <p class="state">Crowsnest could not read this ship’s upgrades and signals.</p>
          {:else}
            <p class="caption" id="{id}-upgrades">
              <span>Upgrades</span>
              {#if loadout.kind === "loaded"}
                <span class="points num">{fittedLabel(loadout.upgrades)}</span>
              {:else}
                <span class="visually-hidden">, loading</span>
              {/if}
            </p>
          {/if}
        </div>
        {#if loadout.kind === "loading"}
          {@render skeletonRow()}
        {:else if loadout.kind === "loaded"}
          {@render itemGrid("upgrades", loadout.upgrades)}
        {/if}
      </div>
    {/if}
    {#if loadout.kind !== "failed"}
      <div class="block">
        <div class="status" role="status" aria-atomic="true">
          <p class="caption" id="{id}-signals">
            <span>Signals</span>
            {#if loadout.kind !== "loaded"}
              <span class="visually-hidden">, loading</span>
            {:else if loadout.signals.length > 0}
              <span class="points num">{flownLabel(loadout.signals.length)}</span>
            {/if}
          </p>
        </div>
        {#if loadout.kind === "loading"}
          {@render skeletonRow()}
        {:else if loadout.kind === "loaded" && loadout.signals.length > 0}
          {@render itemGrid("signals", loadout.signals)}
        {:else if loadout.kind === "loaded"}
          <p class="none">No signals flown.</p>
        {/if}
      </div>
    {/if}
  {/if}

  {#if card}
    <SkillCard id={cardId} content={card.content} anchor={card.anchor} />
  {/if}
</div>

<style>
  .captain {
    position: relative;
    display: flex;
    flex-direction: column;
  }

  .caption {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-3);
    margin: 0;
    font-size: var(--fs-md);
  }

  .points {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .grid {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .cost-label {
    flex: none;
    width: var(--space-3);
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  .tiles {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
    gap: var(--space-2);
    min-width: 0;
  }

  .tile {
    display: grid;
    place-items: center;
    aspect-ratio: 1;
    min-width: 0;
    padding: calc(var(--space-1) / 2);
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    background: none;
    color: var(--text-faint);
    container-type: inline-size;
  }

  button.tile {
    cursor: default;
  }

  button.tile:hover,
  .tile.open {
    background: var(--surface-hover);
    color: var(--text-muted);
  }

  .tile.learned {
    border-color: var(--border-strong);
    background: var(--surface-hover);
    color: var(--text);
  }

  .tile.learned.open {
    border-color: var(--text-muted);
  }

  .tile.fitted {
    border-color: var(--border-strong);
    background: var(--surface-hover);
    color: var(--text);
  }

  .tile.fitted.open {
    border-color: var(--text-muted);
  }

  .tile.empty {
    border: 1px dashed var(--border-strong);
  }

  .tile.empty:hover,
  .tile.empty.open {
    border-color: var(--text-muted);
    background: none;
  }

  .tile.flag {
    padding: var(--space-1);
    border-color: var(--border);
    background: var(--surface-hover);
    color: var(--text);
  }

  .tile.flag:hover,
  .tile.flag.open {
    border-color: var(--text-muted);
  }

  .picture {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .glyph {
    width: 100%;
    height: 100%;
    background-color: currentColor;
    mask-position: center;
    mask-repeat: no-repeat;
    mask-size: contain;
  }

  .initials {
    font-size: var(--fs-xs);
    font-size: calc(var(--fs-xs) * 100cqi / var(--skill-tile));
    font-weight: var(--weight-medium);
  }

  .skeleton {
    background: var(--surface-hover);
    animation: pulse calc(var(--duration-base) * 4) var(--ease-out) infinite alternate;
  }

  @keyframes pulse {
    from {
      opacity: 1;
    }

    to {
      opacity: 0.45;
    }
  }

  .block {
    display: flex;
    flex-direction: column;
    margin-top: var(--space-6);
  }

  .none {
    margin: var(--space-3) 0 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .state {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-md);
  }

  .with-icon {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
  }

  .with-icon :global(svg) {
    flex: none;
    margin-top: 0.125em;
  }

  .error {
    color: var(--text);
  }

  .error :global(svg) {
    color: var(--danger);
  }

  @media (prefers-reduced-motion: reduce) {
    .skeleton {
      animation: none;
    }
  }
</style>
