<script lang="ts">
  import LogPanel from "./LogPanel.svelte";
  import { formatCount, formatDamage, formatInteger, formatRating, formatWinRate, formatXp, MISSING } from "../../lib/format";
  import { entryFate, entryPlace, entryResult, entryTime, entryTitle, perBattle } from "../../lib/shipLog";
  import { personalRatingTier, tierColor, tierName } from "../../lib/tiers";
  import type { LogEntry, Settings, ShipSheet } from "../../lib/types";

  interface Props {
    sheet: ShipSheet;
    counting: boolean;
    rated: boolean;
    settings: Settings;
  }

  let { sheet, counting, rated, settings }: Props = $props();

  const session = $derived(sheet.entries.filter((entry) => entry.thisSession));
  const earlier = $derived(sheet.entries.filter((entry) => !entry.thisSession));
  const columnCount = $derived(rated ? 9 : 7);
  const note = $derived.by(() => {
    const line = sheet.session;
    if (!line || line.battles === 0) {
      return undefined;
    }
    const battles = `${line.battles} ${line.battles === 1 ? "battle" : "battles"} this session`;
    const rating = rated && line.personalRating !== null ? ` · PR ${formatRating(line.personalRating)}` : "";
    return `${battles} · ${formatWinRate(line.winRate)} won${rating}`;
  });

  function number(entry: LogEntry, total: number | null, whole: (value: number) => string): string {
    if (total === null) {
      return MISSING;
    }
    return entry.battles > 1 ? whole(perBattle(entry, total)) : whole(total);
  }
</script>

{#snippet row(entry: LogEntry)}
  {const tier = $derived(rated ? personalRatingTier(entry.personalRating) : null)}
  <tr>
    <th scope="row" class="quiet num" title={entryTitle(entry)}>{entryTime(entry)}</th>
    <td class="place" title={entry.battles > 1 ? "Counted together, shown as averages" : undefined}>
      {entryPlace(entry)}
    </td>
    <td>{entryResult(entry)}<span class="fate">{entryFate(entry)}</span></td>
    <td class="end num">{number(entry, entry.damage, formatDamage)}</td>
    <td class="end num">{number(entry, entry.frags, entry.battles > 1 ? formatCount : formatInteger)}</td>
    <td class="end num">{number(entry, entry.planes, entry.battles > 1 ? formatCount : formatInteger)}</td>
    <td class="end num">{number(entry, entry.xp, formatXp)}</td>
    {#if rated}
      <td
        class="end num"
        style:color={settings.coloredValues && tier ? tierColor(tier) : undefined}
        title={tier ? tierName(tier) : undefined}
      >
        {formatRating(entry.personalRating)}
      </td>
      <td class="end num quiet">{formatRating(entry.ratingAfter)}</td>
    {/if}
  </tr>
{/snippet}

<LogPanel title="Battles" {note}>
  <div class="scroll">
    <table>
      <caption class="visually-hidden">Battles in this ship, newest first</caption>
      <thead>
        <tr>
          <th scope="col">Time</th>
          <th scope="col">Map</th>
          <th scope="col">Result</th>
          <th scope="col" class="end">Damage</th>
          <th scope="col" class="end">Frags</th>
          <th scope="col" class="end">Planes</th>
          <th scope="col" class="end">XP</th>
          {#if rated}
            <th scope="col" class="end" title="Personal rating of that battle alone">PR</th>
            <th scope="col" class="end" title="Your personal rating in this ship after that battle">PR after</th>
          {/if}
        </tr>
      </thead>
      <tbody>
        {#if counting}
          <tr aria-busy="true">
            <th scope="row" class="quiet">{MISSING}</th>
            <td colspan={columnCount - 1} class="quiet"><span class="waiting">Waiting for Wargaming to count your last battle</span></td>
          </tr>
        {/if}
        {#each session as entry (entry.id)}
          {@render row(entry)}
        {/each}
        {#if earlier.length > 0}
          <tr class="divider">
            <th scope="rowgroup" colspan={columnCount}>Earlier</th>
          </tr>
          {#each earlier as entry (entry.id)}
            {@render row(entry)}
          {/each}
        {/if}
        {#if sheet.entries.length === 0 && !counting}
          <tr>
            <td colspan={columnCount} class="quiet empty">
              Battles you finish in this ship are listed here.
            </td>
          </tr>
        {/if}
      </tbody>
    </table>
  </div>
</LogPanel>

<style>
  .scroll {
    overflow-x: auto;
  }

  .place {
    width: 99%;
    max-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .fate {
    margin-left: var(--space-2);
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .divider th {
    height: auto;
    padding: var(--space-4) 0 var(--space-1);
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .waiting {
    animation: pulse calc(var(--duration-base) * 4) var(--ease-out) infinite alternate;
  }

  @keyframes pulse {
    to {
      opacity: 0.55;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .waiting {
      animation: none;
    }
  }
</style>
