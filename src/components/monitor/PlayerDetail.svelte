<script lang="ts" module>
  type SheetTab = "statistics" | "battle";

  let rememberedTab: SheetTab = "statistics";
</script>

<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Button from "../ui/Button.svelte";
  import Icon from "../ui/Icon.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import CaptainBuild from "./CaptainBuild.svelte";
  import PlayerStatistics from "./PlayerStatistics.svelte";
  import { showsCaptainBuild } from "../../lib/captain";
  import { MISSING, RANDOM_SOURCE, romanNumeral, shipClassBadge } from "../../lib/format";
  import { playerLinks } from "../../lib/links";
  import type { Player, Region, Relation, Settings, StatSource } from "../../lib/types";

  interface Props {
    player: Player | null;
    region: Region | null;
    settings: Settings;
    source?: StatSource;
    playing?: string;
    battleId?: string | null;
    onclose: () => void;
  }

  let {
    player: requested,
    region,
    settings,
    source = RANDOM_SOURCE,
    playing = MISSING,
    battleId = null,
    onclose,
  }: Props = $props();
  const id = $props.id();

  let player = $state.raw<Player | null>(null);
  let tab = $state<SheetTab>(rememberedTab);

  $effect.pre(() => {
    if (requested) {
      player = requested;
    }
  });

  let dialog = $state<HTMLDialogElement>();
  let tablist = $state<HTMLElement>();
  let linkError = $state<string | null>(null);

  const TABS: ReadonlyArray<{ id: SheetTab; name: string }> = [
    { id: "statistics", name: "Detailed statistics" },
    { id: "battle", name: "This battle" },
  ];

  const RELATIONS: Record<Relation, string> = {
    me: "You",
    ally: "Ally",
    enemy: "Enemy",
  };

  const stats = $derived(player?.stats ?? null);
  const tabbed = $derived(player !== null && showsCaptainBuild(player.relation));
  const badge = $derived(player?.ship ? shipClassBadge(player.ship.class) : null);
  const links = $derived(player ? playerLinks(region, player.stats, player.name) : []);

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

  function choose(next: SheetTab) {
    tab = next;
    rememberedTab = next;
  }

  function tabIndexFor(key: string, current: number): number | null {
    switch (key) {
      case "ArrowRight":
        return (current + 1) % TABS.length;
      case "ArrowLeft":
        return (current - 1 + TABS.length) % TABS.length;
      case "Home":
        return 0;
      case "End":
        return TABS.length - 1;
      default:
        return null;
    }
  }

  function onTabKeydown(event: KeyboardEvent) {
    const target = tabIndexFor(
      event.key,
      TABS.findIndex((item) => item.id === tab),
    );
    const next = target === null ? undefined : TABS[target];
    if (!next) {
      return;
    }
    event.preventDefault();
    choose(next.id);
    tablist?.querySelector<HTMLElement>(`[data-tab="${next.id}"]`)?.focus();
  }

  async function follow(url: string) {
    linkError = null;
    try {
      await openUrl(url);
    } catch (error) {
      linkError = `The link could not be opened: ${String(error)}`;
    }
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

        {#if tabbed}
          <div class="tabs" role="tablist" aria-label="Player details" bind:this={tablist}>
            {#each TABS as item (item.id)}
              <button
                type="button"
                role="tab"
                id="{id}-tab-{item.id}"
                data-tab={item.id}
                aria-selected={tab === item.id}
                aria-controls="{id}-panel-{item.id}"
                tabindex={tab === item.id ? 0 : -1}
                onclick={() => choose(item.id)}
                onkeydown={onTabKeydown}
              >
                <span class="tab-label" data-label={item.name}>{item.name}</span>
              </button>
            {/each}
          </div>

          <div
            class="tabpanel"
            role="tabpanel"
            id="{id}-panel-statistics"
            aria-labelledby="{id}-tab-statistics"
            tabindex="0"
            hidden={tab !== "statistics"}
          >
            {#if tab === "statistics"}
              <PlayerStatistics {player} {settings} {source} {playing} />
            {/if}
          </div>

          <div
            class="tabpanel"
            role="tabpanel"
            id="{id}-panel-battle"
            aria-labelledby="{id}-tab-battle"
            tabindex="0"
            hidden={tab !== "battle"}
          >
            {#if tab === "battle"}
              <CaptainBuild {player} {battleId} active={requested !== null} />
            {/if}
          </div>
        {:else}
          <PlayerStatistics {player} {settings} {source} {playing} />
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

  .tabs {
    display: flex;
    gap: var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  .tabs button {
    min-height: var(--target-min);
    padding: var(--space-2) 0;
    border: 0;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-md);
    cursor: pointer;
    transition:
      color var(--duration-fast) var(--ease-out),
      box-shadow var(--duration-fast) var(--ease-out);
  }

  .tabs button:hover {
    color: var(--text);
  }

  .tabs button[aria-selected="true"] {
    color: var(--text);
    font-weight: var(--weight-strong);
    box-shadow: inset 0 -2px 0 var(--text);
  }

  .tab-label {
    display: inline-grid;
  }

  .tab-label::after {
    content: attr(data-label) / "";
    height: 0;
    overflow: hidden;
    font-weight: var(--weight-strong);
    visibility: hidden;
  }

  .note {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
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
