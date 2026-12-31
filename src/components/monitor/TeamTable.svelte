<script lang="ts">
  import PlayerRow from "./PlayerRow.svelte";
  import TeamSummary from "./TeamSummary.svelte";
  import SortHead from "../ui/SortHead.svelte";
  import { columnGroups, crampsNames, statHelp, textScale } from "../../lib/columns";
  import { fallbackReason, MISSING, RANDOM_SOURCE, sourceTag } from "../../lib/format";
  import { NO_ROWS, settledRows, slideRows } from "../../lib/rowMotion";
  import { PLAYER_COLUMN, SHIP_COLUMN, sortApplies, sortRows, teamRows } from "../../lib/sort";
  import { KARMA_SETTLED, absentKinds, hasSoloSplit, labelSuffix } from "../../lib/team";
  import { tiersApply } from "../../lib/tiers";
  import type { ColumnSort, KarmaStates, Player, Settings, StatSource } from "../../lib/types";

  interface Props {
    side: "allies" | "enemies";
    title: string;
    players: Player[];
    settings: Settings;
    source?: StatSource;
    playing?: string;
    summary?: boolean;
    marked?: string | null;
    stacked?: boolean;
    sort?: ColumnSort | null;
    karmaStates?: KarmaStates;
    onsort?: (column: string) => void;
    onopen?: (player: Player, row: HTMLTableRowElement) => void;
    onclan?: (player: Player, row: HTMLTableRowElement) => void;
  }

  let {
    side,
    title,
    players,
    settings,
    source = RANDOM_SOURCE,
    playing = MISSING,
    summary = true,
    marked = null,
    stacked = false,
    sort = null,
    karmaStates = KARMA_SETTLED,
    onsort = () => undefined,
    onopen = () => undefined,
    onclan = () => undefined,
  }: Props = $props();
  const id = $props.id();

  let body = $state<HTMLTableSectionElement>();
  let settled = NO_ROWS;
  let tableWidth = $state(0);

  const rated = $derived(tiersApply(source));
  const tag = $derived(sourceTag(source));
  const reason = $derived(fallbackReason(source, playing));
  const groups = $derived(columnGroups(settings.columns, absentKinds(source)));
  const cramped = $derived(tableWidth > 0 && crampsNames(groups, tableWidth, textScale(settings.textSize)));
  const allColumns = $derived(groups.flatMap((group) => group.columns));
  const solo = $derived(settings.soloStats && hasSoloSplit(source.mode));
  const suffix = $derived(labelSuffix(tag, solo));
  const activeSort = $derived(sortApplies(sort, groups) ? sort : null);
  const rows = $derived(sortRows(teamRows(players), activeSort, solo));
  const order = $derived(rows.map((row) => row.key).join("\n"));

  $effect.pre(() => {
    void order;
    settled = body ? settledRows(body) : NO_ROWS;
  });

  $effect(() => {
    void order;
    if (body) {
      slideRows(body, settled);
    }
  });
</script>

<section
  class={["team", side, { stacked }]}
  aria-labelledby={summary ? `${id}-title` : undefined}
  aria-label={summary ? undefined : title}
>
  {#if summary}
    <TeamSummary {title} titleId="{id}-title" {players} {settings} {rated} {solo} {suffix} />
  {/if}
  <p id="{id}-hint" class="visually-hidden">Press Enter to open this player's details.</p>
  {#if reason}
    <p class="visually-hidden">{reason}</p>
  {/if}
  <div class="scroll" bind:clientWidth={tableWidth}>
    <table class={{ cramped }}>
      <caption class="visually-hidden">{title}</caption>
      <colgroup span="2"></colgroup>
      {#each groups as group (group.scope)}
        <colgroup span={group.columns.length}></colgroup>
      {/each}
      <thead>
        <tr class="groups">
          <SortHead column={PLAYER_COLUMN} short="Player" name="Player" sort={activeSort} align="start" rowspan={2} {onsort} />
          <SortHead column={SHIP_COLUMN} short="Ship" name="Ship" title="Ship, by tier and name" sort={activeSort} align="start" rowspan={2} {onsort} />
          {#each groups as group (group.scope)}
            <th scope="colgroup" colspan={group.columns.length} class="group" title={reason ?? undefined}>
              {group.label}{#if tag}<span class="qualifier">{tag}</span>{/if}{#if solo}<span class="qualifier">Solo</span>{/if}
            </th>
          {/each}
        </tr>
        <tr>
          {#each allColumns as column (column.id)}
            <SortHead
              column={column.id}
              short={column.short}
              name={column.name + suffix}
              title="{column.name}{suffix}. {statHelp(column.kind)}"
              sort={activeSort}
              marked={column.id === marked}
              {onsort}
            />
          {/each}
        </tr>
      </thead>
      <tbody bind:this={body}>
        {#each rows as row (row.key)}
          <PlayerRow
            rowKey={row.key}
            player={row.player}
            {groups}
            {settings}
            {rated}
            {solo}
            {suffix}
            {karmaStates}
            describedBy="{id}-hint"
            {onopen}
            {onclan}
          />
        {:else}
          <tr>
            <td class="empty" colspan={2 + allColumns.length}>No players on this team.</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</section>

<style>
  .team {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .scroll {
    flex: 1;
    min-height: 0;
    margin: 0 calc(-1 * var(--cell-pad)) 0 calc(-1 * (var(--cell-pad) + var(--space-4)));
    padding-left: var(--space-4);
    overflow: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    border-spacing: 0;
  }

  thead {
    position: sticky;
    top: calc(var(--scroll-inset-top, 0px) * -1);
    z-index: 1;
    background: var(--table-surface, var(--bg));
  }

  th {
    padding: var(--space-1) var(--cell-pad);
    border-bottom: 1px solid var(--border-strong);
    background: var(--table-surface, var(--bg));
    color: var(--text-muted);
    font-size: var(--fs-xs);
    font-weight: var(--weight-regular);
    white-space: nowrap;
  }

  .group {
    padding-bottom: var(--space-1);
    border-bottom: 0;
    background: linear-gradient(var(--border-strong), var(--border-strong)) center bottom / calc(100% - var(--space-3)) 1px
      no-repeat var(--table-surface, var(--bg));
    text-align: center;
  }

  .qualifier {
    margin-left: var(--space-1);
    color: var(--text-faint);
  }

  .qualifier::before {
    content: "·" / ", ";
    margin-right: var(--space-1);
  }

  .empty {
    padding: var(--space-4) var(--space-2);
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .team:not(.stacked) .scroll {
    --scroll-inset-top: 0px;
  }

  .stacked .scroll {
    overflow: visible;
  }
</style>
