<script lang="ts">
  import StatCell from "../monitor/StatCell.svelte";
  import SortHead from "../ui/SortHead.svelte";
  import { dateLabel, daysAgo, hasBattles, roleName, sortMembers, type ClanColumn } from "../../lib/clan";
  import { MISSING, type StatKind } from "../../lib/format";
  import { NO_ROWS, settledRows, slideRows } from "../../lib/rowMotion";
  import { nextSort } from "../../lib/sort";
  import { isTierable, statTier } from "../../lib/tiers";
  import type { ClanMember, ColumnSort, Settings } from "../../lib/types";

  interface Props {
    members: ClanMember[] | null;
    settings: Settings;
    inBattle: ReadonlySet<string>;
    onmember: (member: ClanMember) => void;
  }

  let { members, settings, inBattle, onmember }: Props = $props();

  type FigureColumn = "battles" | "winRate" | "personalRating" | "avgDamage" | "avgFrags" | "avgXp";

  const FIGURES: ReadonlyArray<{ column: FigureColumn; kind: StatKind; short: string; name: string }> = [
    { column: "battles", kind: "battles", short: "Battles", name: "Battles" },
    { column: "winRate", kind: "winRate", short: "WR", name: "Win rate" },
    { column: "personalRating", kind: "personalRating", short: "PR", name: "Personal rating" },
    { column: "avgDamage", kind: "damage", short: "Dmg", name: "Average damage" },
    { column: "avgFrags", kind: "frags", short: "Frags", name: "Average frags" },
    { column: "avgXp", kind: "xp", short: "XP", name: "Average experience" },
  ];
  const PLACEHOLDER_ROWS = Array.from({ length: 12 }, (_, index) => index);

  let sort = $state.raw<ColumnSort | null>(null);
  let body = $state<HTMLTableSectionElement>();
  let settled = NO_ROWS;

  const rows = $derived(sortMembers(members ?? [], sort));
  const order = $derived(rows.map((member) => member.accountId).join());
  const now = $derived(members ? Date.now() / 1000 : 0);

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

  function sortBy(column: string) {
    sort = nextSort(sort, column as ClanColumn);
  }
</script>

<table>
  <caption class="visually-hidden">Clan members</caption>
  <thead>
    <tr>
      <SortHead column="name" short="Member" name="Member" {sort} align="start" onsort={sortBy} />
      <SortHead column="role" short="Role" name="Role" {sort} align="start" onsort={sortBy} />
      {#each FIGURES as figure (figure.column)}
        <SortHead column={figure.column} short={figure.short} name={figure.name} {sort} onsort={sortBy} />
      {/each}
      <SortHead column="lastBattle" short="Last battle" name="Last battle" {sort} onsort={sortBy} />
    </tr>
  </thead>
  <tbody bind:this={body} aria-busy={members === null || undefined}>
    {#if members === null}
      {#each PLACEHOLDER_ROWS as row (row)}
        <tr>
          <th scope="row"><span class="skeleton">Member name</span></th>
          <td class="role"><span class="skeleton">Midshipman</span></td>
          {#each FIGURES as figure (figure.column)}
            <StatCell kind={figure.kind} label={figure.name} pending />
          {/each}
          <td class="last"><span class="skeleton">3 d ago</span></td>
        </tr>
      {/each}
    {:else}
      {#each rows as member (member.accountId)}
        <tr data-row={member.accountId} class={{ here: inBattle.has(member.name) }}>
          <th scope="row">
            <span class="clip">
              <button type="button" title="Open {member.name} on wows-numbers.com" onclick={() => onmember(member)}>
                {member.name}
              </button>
              {#if inBattle.has(member.name)}
                <span class="mark">In this battle</span>
              {/if}
            </span>
          </th>
          <td class="role" title="Joined {dateLabel(member.joinedAt)}">{roleName(member.role)}</td>
          {#if member.hidden}
            <td class="message" colspan={FIGURES.length}>Hidden profile</td>
          {:else if member.overall === null || !hasBattles(member)}
            <td class="message" colspan={FIGURES.length}>No random battles</td>
          {:else}
            {#each FIGURES as figure (figure.column)}
              {const value = $derived(member.overall[figure.column])}
              <StatCell
                kind={figure.kind}
                label={figure.name}
                {value}
                tier={statTier(figure.kind, value, null)}
                rated={isTierable("account", figure.kind)}
                colored={settings.coloredValues}
                pending={figure.column === "personalRating" && member.ratingState === "pending"}
              />
            {/each}
          {/if}
          <td class="last num" title={member.lastBattleAt === null ? undefined : dateLabel(member.lastBattleAt)}>
            {daysAgo(member.lastBattleAt, now) ?? MISSING}
          </td>
        </tr>
      {/each}
    {/if}
  </tbody>
</table>

<style>
  table {
    width: calc(100% + 2 * var(--cell-pad));
    margin: 0 calc(-1 * var(--cell-pad));
    border-collapse: collapse;
  }

  thead {
    position: sticky;
    top: 0;
    z-index: 1;
  }

  tr {
    height: var(--row-height);
  }

  thead tr {
    height: auto;
  }

  tbody tr > :global(*) {
    transition: background-color var(--duration-fast) var(--ease-out);
  }

  .here > :global(*) {
    background-color: var(--surface-hover);
  }

  tbody tr:hover > :global(*) {
    background-color: var(--surface-hover);
  }

  tbody th,
  tbody td {
    padding: 0 var(--cell-pad);
    border-bottom: 1px solid var(--border);
    font-size: var(--fs-md);
    font-weight: var(--weight-regular);
    text-align: left;
    white-space: nowrap;
  }

  tbody th {
    width: 99%;
    max-width: 0;
  }

  .clip {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    min-width: 0;
    overflow: hidden;
  }

  button {
    flex: 0 1 auto;
    min-width: 0;
    min-height: var(--target-min);
    padding: 0;
    overflow: hidden;
    border: 0;
    background: none;
    font-size: inherit;
    text-align: left;
    text-overflow: ellipsis;
    cursor: pointer;
  }

  button:hover {
    text-decoration: underline;
    text-decoration-thickness: 1px;
    text-underline-offset: 0.2em;
  }

  button:focus-visible {
    outline-offset: -2px;
  }

  .mark {
    flex: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .role,
  .message,
  .last {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  tbody .last {
    text-align: right;
  }

  .message {
    color: var(--text-faint);
  }

  .skeleton {
    border-radius: 2px;
    background: var(--skeleton, var(--surface-hover));
    color: transparent;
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

  @media (prefers-reduced-motion: reduce) {
    .skeleton {
      animation: none;
    }
  }
</style>
