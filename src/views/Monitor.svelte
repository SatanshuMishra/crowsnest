<script lang="ts">
  import { tick } from "svelte";
  import ClanSheet from "../components/clan/ClanSheet.svelte";
  import PlayerDetail from "../components/monitor/PlayerDetail.svelte";
  import StatusView from "../components/monitor/StatusView.svelte";
  import TeamTable from "../components/monitor/TeamTable.svelte";
  import type { ClanRef } from "../lib/clan";
  import { columnGroups, sitsSideBySide, textScale } from "../lib/columns";
  import { matchType, RANDOM_SOURCE } from "../lib/format";
  import { nextSort, sortApplies, sortDirection, sortName } from "../lib/sort";
  import { app } from "../lib/state.svelte";
  import { absentKinds, leftOutNote } from "../lib/team";
  import type { Player } from "../lib/types";

  type Side = "allies" | "enemies";

  interface Selection {
    side: Side;
    name: string;
    row: HTMLElement;
  }

  interface ClanSelection extends ClanRef {
    battleId: string;
    from: Selection | null;
    row: HTMLElement;
  }

  let selection = $state.raw<Selection | null>(null);
  let clanChoice = $state.raw<ClanSelection | null>(null);
  let pageWidth = $state(0);

  const snapshot = $derived(app.snapshot);
  const settings = $derived(app.settings);
  const battle = $derived(snapshot?.battle ?? null);
  const battleShown = $derived(
    battle !== null &&
      (snapshot?.phase === "waiting" || snapshot?.phase === "loading" || snapshot?.phase === "inBattle"),
  );
  const region = $derived(battle?.region ?? snapshot?.install?.region ?? null);
  const source = $derived(battle?.statSource ?? RANDOM_SOURCE);
  const playing = $derived(battle ? matchType(battle.arena.gameType, battle.arena.matchGroup) : undefined);
  const groups = $derived(columnGroups(settings?.columns ?? [], absentKinds(source)));
  const stacked = $derived(
    pageWidth > 0 && !sitsSideBySide(groups, pageWidth, textScale(settings?.textSize ?? "normal")),
  );
  const activeSort = $derived(settings && sortApplies(settings.sort, groups) ? settings.sort : null);
  const names = $derived(
    new Set(battle ? [...battle.allies.players, ...battle.enemies.players].map((player) => player.name) : []),
  );
  const selectedPlayer = $derived.by(() => {
    if (!selection || !battle || !battleShown) {
      return null;
    }
    const team = selection.side === "allies" ? battle.allies : battle.enemies;
    const name = selection.name;
    return team.players.find((player) => player.name === name) ?? null;
  });
  const clan = $derived(clanChoice?.battleId === battle?.id ? clanChoice : null);
  const covered = $derived(selectedPlayer !== null || clan !== null);

  function openPlayer(side: Side, player: Player, row: HTMLElement) {
    selection = { side, name: player.name, row };
  }

  async function focusRow(row: HTMLElement | undefined) {
    await tick();
    if (row?.isConnected) {
      row.focus();
    }
  }

  function closePlayer() {
    if (clan !== null || selection === null) {
      return;
    }
    const row = selection.row;
    selection = null;
    void focusRow(row);
  }

  function openClan(player: Player, row: HTMLElement, from: Selection | null) {
    if (player.clanId === null || player.clanTag === null || region === null || battle === null) {
      return;
    }
    clanChoice = { battleId: battle.id, id: player.clanId, tag: player.clanTag, region, from, row };
    selection = null;
  }

  function closeClan() {
    const row = clan?.row;
    clanChoice = null;
    if (selection === null) {
      void focusRow(row);
    }
  }

  function backToPlayer() {
    selection = clan?.from ?? null;
    clanChoice = null;
  }

  function sortBy(column: string) {
    void app.update({ sort: nextSort(activeSort, column) });
  }
</script>

{#if snapshot && settings}
  <div class="monitor" bind:clientWidth={pageWidth}>
    <main class="content" inert={covered}>
      <StatusView {snapshot} {settings} {battleShown} />
      <p class="visually-hidden" aria-live="polite">
        {activeSort && battleShown ? `Sorted by ${sortName(activeSort)}, ${sortDirection(activeSort)}` : ""}
      </p>
      {#if battle && battleShown}
        {#if groups.length === 0}
          <p class="note">{leftOutNote(settings.columns, source)}</p>
        {/if}
        {#key battle.id}
          <div class="teams" class:stacked>
            <TeamTable
              side="allies"
              title="Allies"
              players={battle.allies.players}
              {settings}
              {source}
              {playing}
              {stacked}
              sort={settings.sort}
              communityKarma={battle.communityKarma}
              onsort={sortBy}
              onopen={(player, row) => openPlayer("allies", player, row)}
              onclan={(player, row) => openClan(player, row, null)}
            />
            <TeamTable
              side="enemies"
              title="Enemies"
              players={battle.enemies.players}
              {settings}
              {source}
              {playing}
              {stacked}
              sort={settings.sort}
              communityKarma={battle.communityKarma}
              onsort={sortBy}
              onopen={(player, row) => openPlayer("enemies", player, row)}
              onclan={(player, row) => openClan(player, row, null)}
            />
          </div>
        {/key}
      {/if}
    </main>
    <PlayerDetail
      player={selectedPlayer}
      battleId={battle?.id ?? null}
      {region}
      {settings}
      {source}
      {playing}
      onclan={(player) => selection && openClan(player, selection.row, selection)}
      onshiplog={() => (app.view = "log")}
      onclose={closePlayer}
    />
    <ClanSheet {clan} {settings} inBattle={names} onback={clan?.from ? backToPlayer : null} onclose={closeClan} />
  </div>
{/if}

<style>
  .monitor {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .content {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-5);
    position: relative;
    --scroll-inset-top: var(--space-5);
    min-height: 0;
    padding: var(--scroll-inset-top) var(--space-5) var(--space-4);
    overflow: auto;
  }

  .teams {
    display: grid;
    flex: 1;
    animation: teams-in calc(var(--duration-base) * 1.25) var(--ease-out);
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-6);
    min-height: 0;
  }

  @keyframes teams-in {
    from {
      opacity: 0;
      translate: 0 var(--space-1);
    }
  }

  .note {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .stacked {
    flex: none;
    grid-template-columns: minmax(0, 1fr);
  }
</style>
