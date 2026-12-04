<script lang="ts" module>
  import { backend } from "../../lib/backend";
  import { cacheByKey } from "../../lib/captain";

  const loadCatalog = cacheByKey((build: number) => backend.skillCatalog(build));
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import Icon from "../ui/Icon.svelte";
  import {
    buildFor,
    captainView,
    gridColumns,
    keepPolling,
    LOADING_VIEW,
    pointsLabel,
    pointsSpent,
    REPORT_POLL_MS,
    SKILL_COSTS,
    skillInitials,
    skillLabel,
    skillRows,
    skillTitle,
    spentLabel,
    type CaptainView,
  } from "../../lib/captain";
  import { shipClassBadge } from "../../lib/format";
  import type { CaptainReport, Player, ShipClass } from "../../lib/types";

  interface Props {
    player: Player;
    battleId: string | null;
    active: boolean;
  }

  interface Shown {
    key: string;
    view: CaptainView;
  }

  interface Outcome {
    view: CaptainView | null;
    again: boolean;
  }

  let { player, battleId, active }: Props = $props();
  const id = $props.id();

  const SKELETON_SLOTS: readonly number[] = [1, 2, 3, 4, 5, 6];

  const name = $derived(player.name);
  const shipClass = $derived<ShipClass>(player.ship?.class ?? "unknown");
  const className = $derived(shipClassBadge(shipClass)?.name ?? null);
  const key = $derived(`${battleId ?? ""}/${shipClass}/${name}`);

  let shown = $state.raw<Shown | null>(null);

  const view = $derived(shown?.key === key ? shown.view : LOADING_VIEW);
  const learned = $derived(view.kind === "learned" ? view : null);
  const learnedIds = $derived(new Set(learned?.learned.map((skill) => skill.id) ?? []));
  const rows = $derived(learned ? skillRows(learned.grid) : []);
  const columns = $derived(learned ? gridColumns(learned.grid) : SKELETON_SLOTS.length);
  const spent = $derived(learned ? pointsSpent(learned.learned) : 0);
  const hasSkills = $derived(learned !== null && learned.learned.length > 0);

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
    let timer: ReturnType<typeof setTimeout> | undefined;

    async function read(): Promise<Outcome> {
      let report: CaptainReport;
      try {
        report = await backend.captainReport();
      } catch (error) {
        return { view: { kind: "failed", reason: String(error) }, again: true };
      }
      const build = buildFor(report, battle, playerName);
      if (!build) {
        return { view: null, again: true };
      }
      if (build.kind !== "learned") {
        return { view: captainView(build, playerClass, null), again: keepPolling(build) };
      }
      try {
        const catalog = await loadCatalog(report.build);
        return { view: captainView(build, playerClass, catalog), again: false };
      } catch (error) {
        return { view: { kind: "failed", reason: String(error) }, again: false };
      }
    }

    async function poll(): Promise<void> {
      const outcome = await read();
      if (stopped) {
        return;
      }
      if (outcome.view) {
        shown = { key: current, view: outcome.view };
      }
      if (outcome.again) {
        timer = setTimeout(poll, REPORT_POLL_MS);
      }
    }

    void poll();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  });
</script>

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
    {:else if view.kind === "notSpotted"}
      <p class="state">This ship has not been spotted yet. Its captain’s skills show here once it is.</p>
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
    <div class="grid" role="group" aria-labelledby="{id}-caption" style:--columns={columns}>
      {#each rows as row (row.cost)}
        <div class="row">
          <span class="cost-label num" aria-hidden="true">{row.cost}</span>
          <ul class="tiles" aria-label={pointsLabel(row.cost)}>
            {#each row.skills as skill (skill.id)}
              {@const isLearned = learnedIds.has(skill.id)}
              <li
                class="tile"
                class:learned={isLearned}
                style:grid-column={String(skill.column)}
                title={skillTitle(skill)}
                aria-label={skillLabel(skill, isLearned)}
              >
                {#if skill.icon}
                  <span class="glyph" style:mask-image={`url("${skill.icon}")`} aria-hidden="true"></span>
                {:else}
                  <span class="initials" aria-hidden="true">{skillInitials(skill.name)}</span>
                {/if}
              </li>
            {/each}
          </ul>
        </div>
      {/each}
    </div>

    <ul class="learned-list" aria-label="Learned skills">
      {#each learned.learned as skill (skill.id)}
        <li>
          <span class="cost num" aria-hidden="true">{skill.cost}</span>
          <div class="skill">
            <p class="name">{skill.name}<span class="visually-hidden">, {pointsLabel(skill.cost)}</span></p>
            {#if skill.description}
              <p class="description">{skill.description}</p>
            {/if}
          </div>
        </li>
      {/each}
    </ul>

    <p class="note">Read from the game’s replay of this battle. Enemy captains show once their ship is spotted.</p>
  {/if}
</div>

<style>
  .captain {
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
    grid-template-columns: repeat(var(--columns), var(--skill-tile));
    grid-auto-rows: var(--skill-tile);
    gap: var(--space-2);
    min-height: var(--skill-tile);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tile {
    display: grid;
    place-items: center;
    padding: calc(var(--space-1) / 2);
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    color: var(--text-faint);
  }

  .tile.learned {
    border-color: var(--border-strong);
    background: var(--surface-hover);
    color: var(--text);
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

  .learned-list {
    margin: var(--space-5) 0 0;
    padding: 0;
    border-top: 1px solid var(--border);
    list-style: none;
  }

  .learned-list li {
    display: flex;
    gap: var(--space-3);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--border);
  }

  .cost {
    flex: none;
    width: var(--space-3);
    color: var(--text-muted);
    font-size: var(--fs-md);
  }

  .skill {
    min-width: 0;
  }

  .name {
    margin: 0;
    font-size: var(--fs-md);
  }

  .description {
    margin: var(--space-1) 0 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    white-space: pre-line;
  }

  .note {
    margin: var(--space-5) 0 0;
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
