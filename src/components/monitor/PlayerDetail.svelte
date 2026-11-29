<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Button from "../ui/Button.svelte";
  import Icon from "../ui/Icon.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import StatCell from "./StatCell.svelte";
  import {
    fallbackReason,
    formatWinRate,
    MISSING,
    RANDOM_SOURCE,
    romanNumeral,
    shipClassBadge,
    sourceTag,
    statModeBattles,
    type StatKind,
  } from "../../lib/format";
  import { playerLinks } from "../../lib/links";
  import {
    absentKinds,
    awaitsShipStats,
    lineValue,
    sheetSplits,
    splitNote,
    type Split,
    type StatScope,
  } from "../../lib/team";
  import { statTier, tiersApply } from "../../lib/tiers";
  import type { ExpectedStats, Player, Region, Relation, Settings, StatLine, StatSource } from "../../lib/types";

  interface Props {
    player: Player | null;
    region: Region | null;
    settings: Settings;
    source?: StatSource;
    playing?: string;
    onclose: () => void;
  }

  let {
    player: requested,
    region,
    settings,
    source = RANDOM_SOURCE,
    playing = MISSING,
    onclose,
  }: Props = $props();
  const id = $props.id();

  let player = $state.raw<Player | null>(null);

  $effect.pre(() => {
    if (requested) {
      player = requested;
    }
  });

  let dialog = $state<HTMLDialogElement>();
  let linkError = $state<string | null>(null);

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

  const ALL_ROWS: ReadonlyArray<{ kind: StatKind; name: string }> = [
    { kind: "battles", name: "Battles" },
    { kind: "winRate", name: "Win rate" },
    { kind: "personalRating", name: "Personal rating" },
    { kind: "damage", name: "Average damage" },
    { kind: "frags", name: "Average frags" },
    { kind: "xp", name: "Average experience" },
  ];

  const RELATIONS: Record<Relation, string> = {
    me: "You",
    ally: "Ally",
    enemy: "Enemy",
  };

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
  const stats = $derived(player?.stats ?? null);
  const badge = $derived(player?.ship ? shipClassBadge(player.ship.class) : null);
  const links = $derived(player ? playerLinks(region, player.stats, player.name) : []);
  const groups = $derived.by<LineGroup[]>(() => {
    if (!player || stats?.kind !== "loaded") {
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

  $effect(() => {
    if (!dialog) {
      return;
    }
    if (requested && !dialog.open) {
      linkError = null;
      dialog.show();
    } else if (!requested && dialog.open) {
      dialog.close();
    }
  });

  function close() {
    dialog?.close();
  }

  function onBackdrop(event: MouseEvent) {
    if (event.target === dialog) {
      close();
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && dialog?.open && !event.defaultPrevented) {
      event.preventDefault();
      close();
    }
  }

  async function follow(url: string) {
    linkError = null;
    try {
      await openUrl(url);
    } catch (error) {
      linkError = `The link could not be opened: ${String(error)}`;
    }
  }

  function isRated(column: LineColumn, kind: StatKind): boolean {
    return rated && (ACCOUNT_RATED.has(kind) || (column.expected !== null && RATIO_RATED.has(kind)));
  }

  function loading(column: LineColumn, kind: StatKind | null): boolean {
    return stats !== null && awaitsShipStats(stats, column.scope, kind);
  }
</script>

<svelte:window onkeydown={onKeydown} />

<dialog bind:this={dialog} class="sheet" aria-labelledby="{id}-title" onclose={onclose} onclick={onBackdrop}>
  <div class="panel">
    {#if player && stats}
      <div class="body">
        <header>
          <div class="heading">
            <p class="relation {player.relation}">{RELATIONS[player.relation]}</p>
            <h2 id="{id}-title">
              {#if player.clanTag}<span class="clan">[{player.clanTag}]</span>{/if}
              {player.name}
            </h2>
            {#if player.ship}
              <p class="ship">
                <span class="tier"><span class="visually-hidden">Tier </span>{romanNumeral(player.ship.tier)}</span>
                {player.ship.name}{#if badge}<span class="class-name"> · {badge.name}</span>{/if}
              </p>
            {:else}
              <p class="ship" title="Ship id {player.shipId}">Unknown ship</p>
            {/if}
          </div>
          <IconButton icon="close" label="Close player details" autofocus onclick={close} />
        </header>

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
                      {@const value = column.line ? lineValue(column.line, row.kind) : null}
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

        {#if links.length > 0}
          <section class="links" aria-labelledby="{id}-links">
            <h3 id="{id}-links">Profiles</h3>
            <div class="link-row">
              {#each links as link (link.id)}
                <Button size="sm" onclick={() => follow(link.url)}>
                  {link.label}
                  <Icon name="external" size={14} />
                  <span class="visually-hidden">(opens in your browser)</span>
                </Button>
              {/each}
            </div>
            {#if linkError}
              <p class="link-error" role="alert">{linkError}</p>
            {/if}
          </section>
        {:else if (stats.kind === "loaded" || stats.kind === "hidden") && region === null}
          <p class="note">Profile links need the server region, which could not be detected.</p>
        {/if}
      </div>
    {/if}
  </div>
</dialog>

<style>
  .sheet {
    position: fixed;
    inset: var(--titlebar-height) 0 0 0;
    z-index: 2;
    width: auto;
    height: auto;
    margin: 0;
    padding: 0;
    border: 0;
    background: color-mix(in srgb, var(--bg) 55%, transparent);
    color: var(--text);
    opacity: 0;
    transition:
      opacity var(--duration-base) var(--ease-out),
      display var(--duration-base) allow-discrete;
  }

  .sheet[open] {
    opacity: 1;
  }

  .panel {
    position: absolute;
    inset: 0 0 0 auto;
    width: min(100vw, 26rem);
    overflow-y: auto;
    border-left: 1px solid var(--border);
    background: var(--surface-raised);
    box-shadow: var(--shadow-pop);
    translate: var(--space-5) 0;
    transition: translate var(--duration-base) var(--ease-out);
  }

  .sheet[open] .panel {
    translate: 0 0;
  }

  @starting-style {
    .sheet[open] {
      opacity: 0;
    }

    .sheet[open] .panel {
      translate: var(--space-5) 0;
    }
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    min-height: 100%;
    padding: var(--space-5);
  }

  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .heading {
    display: grid;
    gap: var(--space-1);
    min-width: 0;
  }

  .relation {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-weight: var(--weight-strong);
    letter-spacing: var(--tracking-display);
    overflow-wrap: anywhere;
  }

  .clan {
    color: var(--text-faint);
    font-weight: var(--weight-regular);
  }

  .ship {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-md);
  }

  .class-name {
    margin-left: var(--space-1);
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

  .links {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-top: auto;
    padding-top: var(--space-4);
    border-top: 1px solid var(--border);
  }

  h3 {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    font-weight: var(--weight-regular);
  }

  .link-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .link-error {
    margin: 0;
    color: var(--danger);
    font-size: var(--fs-sm);
  }
</style>
