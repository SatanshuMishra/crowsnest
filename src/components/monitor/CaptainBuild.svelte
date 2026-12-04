<script lang="ts" module>
  import { backend } from "../../lib/backend";
  import {
    buildFor,
    cacheByKey,
    captainView,
    impactsFor,
    NO_IMPACTS,
    type CaptainView,
    type ImpactsById,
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

  async function readImpacts(battleId: string, playerName: string): Promise<ImpactsById | null> {
    try {
      return impactsFor(await backend.captainImpacts(), battleId, playerName);
    } catch {
      return null;
    }
  }
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import Icon from "../ui/Icon.svelte";
  import SkillCard from "./SkillCard.svelte";
  import {
    gridColumns,
    LOADING_VIEW,
    neighbour,
    pointsLabel,
    pointsSpent,
    SKILL_COSTS,
    skillInitials,
    skillLabel,
    skillRows,
    spentLabel,
    tabStop,
  } from "../../lib/captain";
  import { shipClassBadge } from "../../lib/format";
  import type { Player, SkillSlot } from "../../lib/types";

  interface Props {
    player: Player;
    battleId: string | null;
    active: boolean;
  }

  interface Shown {
    key: string;
    view: CaptainView;
  }

  interface ShownImpacts {
    key: string;
    impacts: ImpactsById;
  }

  interface TileRef {
    key: string;
    id: number;
  }

  interface OpenTile extends TileRef {
    tile: HTMLElement;
  }

  let { player, battleId, active }: Props = $props();
  const id = $props.id();
  const cardId = `${id}-card`;

  const SKELETON_SLOTS: readonly number[] = [1, 2, 3, 4, 5, 6];

  const name = $derived(player.name);
  const shipClass = $derived<ShipClass>(player.ship?.class ?? "unknown");
  const className = $derived(shipClassBadge(shipClass)?.name ?? null);
  const key = $derived(`${battleId ?? ""}/${shipClass}/${name}`);

  let shown = $state.raw<Shown | null>(null);
  let shownImpacts = $state.raw<ShownImpacts | null>(null);
  let grid = $state<HTMLElement>();
  let focused = $state<number | null>(null);
  let pinned = $state.raw<TileRef | null>(null);
  let open = $state.raw<OpenTile | null>(null);
  let hovered: number | null = null;

  const view = $derived(shown?.key === key ? shown.view : LOADING_VIEW);
  const impacts = $derived(shownImpacts?.key === key ? shownImpacts.impacts : NO_IMPACTS);
  const learned = $derived(view.kind === "learned" ? view : null);
  const learnedIds = $derived(new Set(learned?.learned.map((skill) => skill.id) ?? []));
  const rows = $derived(learned ? skillRows(learned.grid) : []);
  const columns = $derived(learned ? gridColumns(learned.grid) : SKELETON_SLOTS.length);
  const spent = $derived(learned ? pointsSpent(learned.learned) : 0);
  const hasSkills = $derived(learned !== null && learned.learned.length > 0);
  const stop = $derived(tabStop(rows, focused));
  const pinnedId = $derived(pinned?.key === key ? pinned.id : null);
  const card = $derived.by(() => {
    const current = open?.key === key ? open : null;
    const skill = current ? learned?.grid.skills.find((candidate) => candidate.id === current.id) : undefined;
    return current && skill ? { skill, tile: current.tile } : null;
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
    if (untrack(() => shownImpacts?.key === current)) {
      return;
    }
    let stopped = false;
    void readImpacts(battle, playerName).then((read) => {
      if (!stopped && read) {
        shownImpacts = { key: current, impacts: read };
      }
    });
    return () => {
      stopped = true;
    };
  });

  function tileFor(skillId: number): HTMLElement | null {
    return grid?.querySelector<HTMLElement>(`[data-skill="${skillId}"]`) ?? null;
  }

  function show(skillId: number) {
    const tile = tileFor(skillId);
    open = tile ? { key, id: skillId, tile } : null;
  }

  function restore() {
    const holder = hovered ?? pinnedId ?? (grid?.contains(document.activeElement) ? focused : null);
    if (holder === null) {
      open = null;
    } else {
      show(holder);
    }
  }

  function onTilePointerEnter(skillId: number) {
    hovered = skillId;
    show(skillId);
  }

  function onGridPointerLeave() {
    hovered = null;
    restore();
  }

  function dismiss() {
    pinned = null;
    open = null;
  }

  function onTileFocus(skillId: number) {
    focused = skillId;
    show(skillId);
  }

  function toggle(skillId: number) {
    focused = skillId;
    pinned = pinnedId === skillId ? null : { key, id: skillId };
    show(skillId);
  }

  function onTileKeydown(event: KeyboardEvent, skill: SkillSlot) {
    const next = neighbour(rows, skill, event.key);
    if (!next) {
      return;
    }
    event.preventDefault();
    tileFor(next.id)?.focus();
  }

  function onGridFocusout(event: FocusEvent) {
    if (!grid?.contains(event.relatedTarget as Node | null)) {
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
    if (card && !grid?.contains(event.target as Node | null)) {
      dismiss();
    }
  }
</script>

<svelte:window onkeydowncapture={onWindowKeydown} onclick={onWindowClick} />

<div class="captain">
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
      bind:this={grid}
      onpointerleave={onGridPointerLeave}
      onfocusout={onGridFocusout}
    >
      {#each rows as row (row.cost)}
        <div class="row">
          <span class="cost-label num" aria-hidden="true">{row.cost}</span>
          <div class="tiles" role="group" aria-label={pointsLabel(row.cost)}>
            {#each row.skills as skill (skill.id)}
              {@const isLearned = learnedIds.has(skill.id)}
              {@const isOpen = card?.skill.id === skill.id}
              <button
                type="button"
                class="tile"
                class:learned={isLearned}
                class:open={isOpen}
                style:grid-column={String(skill.column)}
                data-skill={skill.id}
                tabindex={skill.id === stop ? 0 : -1}
                aria-label={skillLabel(skill, isLearned)}
                aria-describedby={isOpen ? cardId : undefined}
                onpointerenter={() => onTilePointerEnter(skill.id)}
                onfocus={() => onTileFocus(skill.id)}
                onclick={() => toggle(skill.id)}
                onkeydown={(event) => onTileKeydown(event, skill)}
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

    {#if card}
      <SkillCard
        id={cardId}
        skill={card.skill}
        learned={learnedIds.has(card.skill.id)}
        impact={impacts.get(card.skill.id) ?? null}
        anchor={card.tile}
      />
    {/if}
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
