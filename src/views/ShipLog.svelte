<script lang="ts">
  import BattleList from "../components/log/BattleList.svelte";
  import LogHeadline from "../components/log/LogHeadline.svelte";
  import ShipArmament from "../components/log/ShipArmament.svelte";
  import ShipAverages from "../components/log/ShipAverages.svelte";
  import ShipRecords from "../components/log/ShipRecords.svelte";
  import ShipResults from "../components/log/ShipResults.svelte";
  import Button from "../components/ui/Button.svelte";
  import Icon from "../components/ui/Icon.svelte";
  import IconButton from "../components/ui/IconButton.svelte";
  import { backend } from "../lib/backend";
  import { focusViewHeading } from "../lib/focus";
  import { romanNumeral, shipClassBadge, statModeBattles, statModeName } from "../lib/format";
  import { countLabel, sheetFor } from "../lib/shipLog";
  import { app } from "../lib/state.svelte";
  import { tiersApply } from "../lib/tiers";
  import type { StatMode } from "../lib/types";

  let chosenMode = $state<StatMode | null>(null);

  const log = $derived(app.log);
  const settings = $derived(app.settings);
  const ship = $derived(log?.ship ?? null);
  const badge = $derived(ship ? shipClassBadge(ship.class) : null);
  const sheet = $derived(log ? sheetFor(log, chosenMode) : null);
  const rated = $derived(sheet !== null && tiersApply({ mode: sheet.mode, fallback: false }));
  const counting = $derived(log?.count.kind === "counting" && sheet?.mode === log.mode);
</script>

<main class="log" aria-busy={log?.state.kind === "loading" || undefined}>
  <div class="column">
    <header>
      <IconButton icon="back" label="Back to the battle" onclick={() => (app.view = "monitor")} />
      <div class="heading">
        <h1 tabindex="-1" {@attach focusViewHeading}>
          <span class="visually-hidden">Ship log, </span>{ship?.name ?? "Ship log"}
        </h1>
        {#if ship}
          <p>
            <span><span class="visually-hidden">Tier </span>{romanNumeral(ship.tier)}{#if badge}&ensp;{badge.name}{/if}</span>
            {#if log?.playerName}<span>{log.playerName}</span>{/if}
          </p>
        {/if}
      </div>
      {#if log && log.sheets.length > 1 && sheet}
        <div class="modes" role="group" aria-label="Battle type">
          {#each log.sheets as entry (entry.mode)}
            <button
              type="button"
              aria-pressed={entry.mode === sheet.mode}
              title="Your {statModeBattles(entry.mode)} in this ship"
              onclick={() => (chosenMode = entry.mode)}
            >
              {statModeName(entry.mode)}
            </button>
          {/each}
        </div>
      {/if}
    </header>

    {#if log?.state.kind === "ready" && sheet && settings}
      <p class={["count", { late: log.count.kind === "late" }]} aria-live="polite">
        {#if log.count.kind === "counting"}<Icon name="refresh" size={14} />{/if}
        {countLabel(log.count)}
      </p>
      {#if sheet.lines.all === null}
        <section class="state">
          <h2>First battle in this ship</h2>
          <p>Wargaming has no {statModeBattles(sheet.mode)} in it for you yet. The log fills in after this one.</p>
        </section>
      {:else}
        <LogHeadline {sheet} expected={log.expected} {rated} {settings} />
        <div class="sheets">
          <div class="side wide">
            <BattleList {sheet} {counting} {rated} {settings} />
            <ShipAverages {sheet} expected={log.expected} {rated} {settings} />
          </div>
          <div class="side">
            <ShipRecords {sheet} />
            <ShipArmament {sheet} />
            <ShipResults {sheet} />
          </div>
        </div>
      {/if}
    {:else if log?.state.kind === "hidden"}
      <section class="state">
        <h2>Your profile is hidden</h2>
        <p>
          Wargaming shares no statistics for a hidden profile, not even with you here. In the game, open your profile and
          turn off the option that hides it, then press Refresh.
        </p>
      </section>
    {:else if log?.state.kind === "unavailable"}
      <section class="state">
        <h2>The ship log could not be loaded</h2>
        <p>{log.state.reason}</p>
        <Button onclick={() => void backend.refreshShipLog()}>Try again</Button>
      </section>
    {:else if log?.state.kind === "loading"}
      <section class="state">
        <h2>Loading your ship</h2>
        <div class="skeletons" aria-hidden="true">
          <span></span>
          <span></span>
          <span></span>
        </div>
      </section>
    {:else}
      <section class="state">
        <h2>No battle yet</h2>
        <p>
          The log opens on the ship you are playing as soon as a battle loads, and stays on it until you bring another
          one.
        </p>
      </section>
    {/if}
  </div>
</main>

<style>
  .log {
    position: relative;
    height: 100%;
    overflow-y: auto;
  }

  .column {
    display: grid;
    gap: var(--space-4);
    max-width: var(--log-width);
    margin: 0 auto;
    padding: var(--space-5) var(--space-5) var(--space-6);
  }

  header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-left: calc(-1 * var(--space-2));
  }

  .heading {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 var(--space-3);
    min-width: 0;
  }

  h1,
  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-weight: var(--weight-strong);
    letter-spacing: var(--tracking-display);
  }

  p {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-md);
  }

  .heading p {
    display: flex;
    gap: var(--space-2);
  }

  .heading p > span + span::before {
    content: "·" / "";
    margin-right: var(--space-2);
    color: var(--text-faint);
  }

  .modes {
    display: inline-flex;
    flex: none;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
  }

  .modes button {
    min-height: var(--target-min);
    padding: 0 var(--space-3);
    border: 0;
    background: transparent;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out);
  }

  .modes button + button {
    border-left: 1px solid var(--border);
  }

  .modes button:hover {
    color: var(--text);
  }

  .modes button[aria-pressed="true"] {
    background: var(--accent);
    color: var(--accent-contrast);
  }

  .count {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--fs-sm);
  }

  .count :global(svg) {
    animation: spin 0.9s linear infinite;
  }

  .late {
    color: var(--warning);
  }

  @keyframes spin {
    to {
      rotate: 1turn;
    }
  }

  .sheets {
    display: grid;
    align-items: start;
    grid-template-columns: minmax(0, 1.55fr) minmax(0, 1fr);
    gap: var(--space-6);
    padding-top: var(--space-2);
  }

  .side {
    display: grid;
    gap: var(--space-6);
    min-width: 0;
  }

  .state {
    display: grid;
    justify-items: start;
    gap: var(--space-3);
    max-width: var(--measure);
    padding: calc(var(--space-6) * 2) 0;
  }

  .skeletons {
    display: grid;
    gap: var(--space-2);
    width: 100%;
  }

  .skeletons span {
    height: var(--row-height);
    border-radius: 2px;
    background: var(--surface-hover);
    animation: pulse calc(var(--duration-base) * 4) var(--ease-out) infinite alternate;
  }

  @keyframes pulse {
    to {
      opacity: 0.45;
    }
  }

  @media (width < 1100px) {
    .sheets {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .skeletons span,
    .count :global(svg) {
      animation: none;
    }
  }
</style>
