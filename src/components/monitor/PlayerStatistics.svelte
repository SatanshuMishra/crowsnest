<script lang="ts">
  import Icon from "../ui/Icon.svelte";
  import StatCell from "./StatCell.svelte";
  import {
    fallbackReason,
    formatWinRate,
    MISSING,
    RANDOM_SOURCE,
    sourceTag,
    statModeBattles,
    type StatKind,
  } from "../../lib/format";
  import {
    absentKinds,
    awaitsShipStats,
    lineValue,
    sheetSplits,
    splitNote,
    type LineKind,
  } from "../../lib/team";
  import type { StatScope } from "../../lib/columns";
  import { statTier, tiersApply } from "../../lib/tiers";
  import type { ExpectedStats, Player, Settings, Split, StatLine, StatSource } from "../../lib/types";

  interface Props {
    player: Player;
    settings: Settings;
    source?: StatSource;
    playing?: string;
  }

  let { player, settings, source = RANDOM_SOURCE, playing = MISSING }: Props = $props();

  interface LineColumn {
    id: string;
    name: string;
    title: string;
    spoken: string;
    scope: StatScope;
    line: StatLine | null;
    expected: ExpectedStats | null;
  }

  interface LineGroup {
    id: string;
    name: string;
    pending: boolean;
    columns: LineColumn[];
  }

  const ALL_ROWS: ReadonlyArray<{ kind: LineKind; name: string }> = [
    { kind: "battles", name: "Battles" },
    { kind: "winRate", name: "Win rate" },
    { kind: "personalRating", name: "Personal rating" },
    { kind: "damage", name: "Average damage" },
    { kind: "frags", name: "Average frags" },
    { kind: "xp", name: "Average experience" },
  ];

  const ACCOUNT_RATED: ReadonlySet<StatKind> = new Set<StatKind>(["winRate", "personalRating"]);
  const RATIO_RATED: ReadonlySet<StatKind> = new Set<StatKind>(["damage", "frags"]);

  const rated = $derived(tiersApply(source));
  const splits = $derived(sheetSplits(source.mode));
  const absent = $derived(absentKinds(source));
  const rows = $derived(ALL_ROWS.filter((row) => !absent.has(row.kind)));
  const note = $derived(splitNote(source.mode));
  const reason = $derived(fallbackReason(source, playing));
  const tag = $derived(sourceTag(source));
  const battlesName = $derived(statModeBattles(source.mode));
  const stats = $derived(player.stats);
  const groups = $derived.by<LineGroup[]>(() => {
    if (stats.kind !== "loaded") {
      return [];
    }
    const account: LineGroup = {
      id: "account",
      name: "Account",
      pending: false,
      columns: columnsFor(
        "account",
        { all: stats.overall, solo: stats.overallSolo, div2: stats.overallDiv2, div3: stats.overallDiv3 },
        null,
      ),
    };
    const ship: LineGroup = {
      id: "ship",
      name: "This ship",
      pending: stats.shipState === "pending",
      columns: columnsFor(
        "ship",
        { all: stats.ship, solo: stats.shipSolo, div2: stats.shipDiv2, div3: stats.shipDiv3 },
        player.expected,
      ),
    };
    return stats.ship !== null || ship.pending ? [account, ship] : [account];
  });

  function columnsFor(
    group: StatScope,
    lines: Record<Split, StatLine | null>,
    expected: ExpectedStats | null,
  ): LineColumn[] {
    return splits.map((split) => ({
      id: `${group}-${split.id}`,
      name: split.name,
      title: split.title,
      spoken: split.spoken,
      scope: group,
      line: lines[split.id],
      expected,
    }));
  }

  function isRated(column: LineColumn, kind: StatKind): boolean {
    return rated && (ACCOUNT_RATED.has(kind) || (column.expected !== null && RATIO_RATED.has(kind)));
  }

  function loading(column: LineColumn, kind: StatKind | null): boolean {
    return awaitsShipStats(stats, column.scope, kind);
  }
</script>

<div class="statistics">
  {#if stats.kind === "loaded"}
    {#each groups as group (group.id)}
      <table class="lines">
        <caption>
          {group.name}{#if tag}<span class="qualifier">{tag}</span>{/if}
        </caption>
        <thead>
          <tr>
            <td></td>
            {#each group.columns as column (column.id)}
              <th scope="col" class="num" title={column.title}>{column.name}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each rows as row (row.kind)}
            <tr>
              <th scope="row">{row.name}</th>
              {#each group.columns as column (column.id)}
                {const value = $derived(column.line ? lineValue(column.line, row.kind) : null)}
                <StatCell
                  kind={row.kind}
                  label="{row.name}, {group.name.toLowerCase()}, {column.spoken}"
                  {value}
                  tier={rated ? statTier(row.kind, value, column.expected) : null}
                  rated={isRated(column, row.kind)}
                  colored={settings.coloredValues}
                  pending={loading(column, row.kind)}
                />
              {/each}
            </tr>
          {/each}
          <tr>
            <th scope="row">Survival rate</th>
            {#each group.columns as column (column.id)}
              {#if loading(column, null)}
                <StatCell
                  kind="winRate"
                  label="Survival rate, {group.name.toLowerCase()}, {column.spoken}"
                  rated={false}
                  pending
                />
              {:else}
                <td class="num plain">{formatWinRate(column.line?.survivalRate)}</td>
              {/if}
            {/each}
          </tr>
        </tbody>
      </table>
    {/each}
    {#if stats.shipState === "unavailable"}
      <p class="note">Wargaming did not return ship statistics for this player. Press Refresh to try again.</p>
    {:else if stats.shipState === "ready" && stats.ship === null}
      <p class="note">This player has no {battlesName} in this ship yet.</p>
    {/if}
    {#if reason}
      <p class="note">{reason}</p>
    {/if}
    <p class="note">
      {#if note}{note}{/if}
      {#if rated}
        Personal rating uses expected values from wows-numbers.com.
      {:else}
        Values are not rated, because tiers and personal rating measure battles against other players.
      {/if}
      {#if absent.has("damage")}
        Wargaming keeps no damage or frags for {battlesName}.
      {/if}
    </p>
  {:else if stats.kind === "pending"}
    <p class="state" aria-busy="true">Loading statistics from Wargaming.</p>
  {:else if stats.kind === "bot"}
    <p class="state">This is a bot. Bots have no statistics.</p>
  {:else if stats.kind === "hidden"}
    <p class="state with-icon">
      <Icon name="eyeOff" />
      This player has hidden their profile, so Wargaming shares no statistics for it.
    </p>
  {:else if stats.kind === "notFound"}
    <p class="state">Wargaming has no account with this name on this server.</p>
  {:else if stats.kind === "failed"}
    <p class="state with-icon error">
      <Icon name="error" />
      <span>Statistics are unavailable: {stats.reason}</span>
    </p>
  {/if}
</div>

<style>
  .statistics {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .lines {
    width: 100%;
    border-collapse: collapse;
  }

  .lines caption {
    padding-bottom: var(--space-2);
    font-size: var(--fs-md);
    text-align: left;
  }

  .lines th {
    padding: 0 var(--cell-pad);
    border-bottom: 1px solid var(--border);
    color: var(--text-muted);
    font-size: var(--fs-sm);
    font-weight: var(--weight-regular);
    text-align: left;
    white-space: nowrap;
  }

  .lines th:first-child {
    padding-left: 0;
  }

  .qualifier {
    margin-left: var(--space-1);
    color: var(--text-faint);
  }

  .qualifier::before {
    content: "·" / ", ";
    margin-right: var(--space-1);
  }

  .lines thead th {
    padding-bottom: var(--space-2);
    border-bottom-color: var(--border-strong);
    font-size: var(--fs-xs);
    text-align: right;
  }

  .lines thead td {
    border-bottom: 1px solid var(--border-strong);
  }

  .lines tr {
    height: var(--row-height);
  }

  .lines :global(td) {
    font-size: var(--fs-md);
  }

  .lines :global(td:last-child) {
    padding-right: 0;
  }

  .plain {
    padding: 0 var(--cell-pad);
    border-bottom: 1px solid var(--border);
    text-align: right;
    white-space: nowrap;
  }

  .note {
    margin: 0;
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
</style>
