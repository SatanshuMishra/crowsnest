<script lang="ts">
  import StatCell from "./StatCell.svelte";
  import { divisionLetter, romanNumeral, shipClassBadge } from "../../lib/format";
  import type { ColumnGroup, StatColumn } from "../../lib/columns";
  import { awaitsShipStats, columnValue, playerLines, type PlayerLines } from "../../lib/team";
  import { highlightTier, isTierable, statTier, tierColor } from "../../lib/tiers";
  import type { CommunityKarmaState, Player, Settings } from "../../lib/types";

  interface Props {
    rowKey: string;
    player: Player;
    groups: readonly ColumnGroup[];
    settings: Settings;
    rated?: boolean;
    solo: boolean;
    suffix?: string;
    communityKarma?: CommunityKarmaState;
    describedBy: string;
    onopen: (player: Player, row: HTMLTableRowElement) => void;
    onclan: (player: Player, row: HTMLTableRowElement) => void;
  }

  let {
    rowKey,
    player,
    groups,
    settings,
    rated = true,
    solo,
    suffix = "",
    communityKarma = "ready",
    describedBy,
    onopen,
    onclan,
  }: Props = $props();

  const MESSAGE_COLUMNS = 3;

  let row = $state<HTMLTableRowElement>();

  const stats = $derived(player.stats);
  const lines = $derived(playerLines(player.stats, solo));
  const allColumns = $derived(groups.flatMap((group) => group.columns));
  const statCount = $derived(allColumns.length);
  const isMe = $derived(player.relation === "me");
  const division = $derived(player.division === null ? null : divisionLetter(player.division));
  const badge = $derived(player.ship ? shipClassBadge(player.ship.class) : null);
  const highlight = $derived(
    rated && settings.highlight !== "none" && lines ? highlightTier(settings.highlightStat, lines, player.expected) : null,
  );

  function open() {
    if (row) {
      onopen(player, row);
    }
  }

  function openClan(event: MouseEvent) {
    event.stopPropagation();
    if (row) {
      onclan(player, row);
    }
  }

  function gapFor(group: ColumnGroup, found: PlayerLines): string | null {
    if (group.scope === "account" || stats.kind !== "loaded") {
      return null;
    }
    if (group.scope === "ship" ? found.ship : found.sameClass) {
      return null;
    }
    if (stats.shipState === "unavailable") {
      return "Ship stats unavailable";
    }
    return group.scope === "ship" ? "No battles in this ship" : "No battles in this class";
  }

  function missingReason(column: StatColumn): string | undefined {
    if (column.kind !== "communityKarma") {
      return undefined;
    }
    return communityKarma === "unavailable" ? "wows-karma.com did not answer" : "Not on wows-karma.com yet";
  }

  function expectedFor(column: StatColumn) {
    return column.scope === "ship" ? player.expected : null;
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.target === row && (event.key === "Enter" || event.key === " ")) {
      event.preventDefault();
      open();
    }
  }
</script>

<tr
  bind:this={row}
  tabindex="0"
  data-row={rowKey}
  class:me={isMe}
  class:edge={highlight !== null && settings.highlight === "edge"}
  class:fill={highlight !== null && settings.highlight === "fill"}
  style:--row-tier={highlight ? tierColor(highlight) : undefined}
  aria-busy={stats.kind === "pending" || undefined}
  aria-describedby={describedBy}
  onclick={open}
  {onkeydown}
>
  <th scope="row" class="player">
    <span class="clip">
      {#if settings.showClanTags && player.clanTag}
        {#if player.clanId !== null}
          <button type="button" class="clan" tabindex="-1" title="Open clan {player.clanTag}" onclick={openClan}>
            [{player.clanTag}]
          </button>
        {:else}
          <span class="clan">[{player.clanTag}]</span>
        {/if}
      {/if}
      <span class="name" title={player.name}>{player.name}</span>
      {#if division}
        <span class="division" title="Division {division}" aria-hidden="true">({division})</span>
        <span class="visually-hidden">, division {division}</span>
      {/if}
      {#if isMe}
        <span class="visually-hidden">(You)</span>
      {/if}
    </span>
  </th>
  <td class="ship">
    {#if player.ship}
      <span class="clip">
        {#if badge}
          <span class="class-badge" title={badge.name} aria-hidden="true">{badge.short}</span>
          <span class="visually-hidden">{badge.name}</span>
        {/if}
        <span class="tier"><span class="visually-hidden">Tier </span>{romanNumeral(player.ship.tier)}</span>
        <span class="ship-name" title={badge ? `${player.ship.name}, ${badge.name}` : player.ship.name}>{player.ship.name}</span>
      </span>
    {:else}
      <span class="clip unknown" title="Ship id {player.shipId}">Unknown ship</span>
    {/if}
  </td>
  {#if statCount === 0}{:else if stats.kind === "pending"}
    {#each allColumns as column (column.id)}
      <StatCell kind={column.kind} label={column.name + suffix} pending />
    {/each}
  {:else if stats.kind === "bot"}
    <td class="message" colspan={statCount}>Bot</td>
  {:else if stats.kind === "hidden"}
    <td class="message" colspan={statCount}>Hidden profile</td>
  {:else if stats.kind === "notFound"}
    <td class="message" colspan={statCount}>Not found on Wargaming</td>
  {:else if stats.kind === "failed"}
    <td class="message" colspan={statCount} title={stats.reason}>
      Unavailable<span class="visually-hidden">: {stats.reason}</span>
    </td>
  {:else if lines}
    {#each groups as group (group.scope)}
      {@const gap = gapFor(group, lines)}
      {@const waiting = stats.kind === "loaded" && awaitsShipStats(stats, group.scope, null)}
      {#if gap !== null && !waiting && group.columns.length >= MESSAGE_COLUMNS}
        <td
          class="message"
          colspan={group.columns.length}
          title={gap === "Ship stats unavailable"
            ? "Wargaming did not return ship statistics. Press Refresh to try again."
            : undefined}
        >
          {gap}
        </td>
      {:else}
        {#each group.columns as column (column.id)}
          {@const value = columnValue(column, lines)}
          <StatCell
            kind={column.kind}
            label={column.name + suffix}
            {value}
            missing={gap ?? missingReason(column)}
            tier={rated ? statTier(column.kind, value, expectedFor(column)) : null}
            rated={rated && isTierable(column.scope, column.kind)}
            colored={settings.coloredValues}
            pending={awaitsShipStats(stats, column.scope, column.kind) ||
              (column.kind === "communityKarma" && communityKarma === "pending")}
          />
        {/each}
      {/if}
    {/each}
  {/if}
</tr>

<style>
  tr {
    height: var(--row-height);
    cursor: pointer;
  }

  tr > :global(*) {
    transition: background-color var(--duration-fast) var(--ease-out);
  }

  .me > :global(*) {
    background-color: var(--me-fill);
  }

  tr:hover > :global(*) {
    background-color: var(--surface-hover);
  }

  tr:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  .me .name {
    font-weight: var(--weight-strong);
  }

  .fill > :global(*) {
    background-image: linear-gradient(
      color-mix(in srgb, var(--row-tier) var(--highlight-fill-alpha), transparent),
      color-mix(in srgb, var(--row-tier) var(--highlight-fill-alpha), transparent)
    );
  }

  .player {
    position: relative;
  }

  .edge .player::before {
    position: absolute;
    top: 50%;
    left: calc(-1 * (var(--space-2) + var(--pip-size) - var(--cell-pad)));
    width: var(--pip-size);
    height: var(--pip-size);
    border-radius: 1px;
    background: var(--row-tier);
    content: "";
    translate: 0 -50%;
  }

  th,
  td {
    padding: 0 var(--cell-pad);
    border-bottom: 1px solid var(--border);
    font-size: var(--fs-md);
    font-weight: var(--weight-regular);
    text-align: left;
    white-space: nowrap;
  }

  .player,
  .ship {
    max-width: 0;
    min-width: calc(var(--space-6) * 2.5);
  }

  .player {
    width: 53%;
  }

  .ship {
    width: 47%;
  }

  :global(.cramped) .player {
    width: 60%;
  }

  :global(.cramped) .ship {
    width: 40%;
  }

  :global(.cramped) .class-badge {
    display: none;
  }

  .clip {
    display: flex;
    align-items: baseline;
    gap: var(--cell-pad);
    min-width: 0;
    overflow: hidden;
  }

  .clip > :global(*) {
    flex: none;
  }

  .name,
  .ship-name {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .clan {
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  button.clan {
    position: relative;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
    transition: color var(--duration-fast) var(--ease-out);
  }

  button.clan::before {
    position: absolute;
    inset: calc(-0.5 * var(--row-height) + 0.7em) calc(-1 * var(--cell-pad));
    content: "";
  }

  button.clan:hover {
    color: var(--text);
    text-decoration: underline;
    text-decoration-thickness: 1px;
    text-underline-offset: 0.2em;
  }

  .division {
    color: var(--division);
  }

  .class-badge {
    order: 1;
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  .tier {
    min-width: 1.3em;
    color: var(--text-muted);
    text-align: right;
  }

  .unknown {
    color: var(--text-faint);
  }

  .message {
    max-width: 0;
    overflow: hidden;
    color: var(--text-faint);
    font-size: var(--fs-sm);
    text-overflow: ellipsis;
  }
</style>
