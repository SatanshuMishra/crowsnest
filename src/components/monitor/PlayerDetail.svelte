<script lang="ts" module>
  type SheetTab = "statistics" | "battle";

  let rememberedTab: SheetTab = "statistics";
</script>

<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Button from "../ui/Button.svelte";
  import Icon from "../ui/Icon.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import Sheet from "../ui/Sheet.svelte";
  import TabList from "../ui/TabList.svelte";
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
    onclan: (player: Player) => void;
    onshiplog: () => void;
    onclose: () => void;
  }

  let {
    player: requested,
    region,
    settings,
    source = RANDOM_SOURCE,
    playing = MISSING,
    battleId = null,
    onclan,
    onshiplog,
    onclose,
  }: Props = $props();
  const id = $props.id();

  let player = $state.raw<Player | null>(null);
  let tab = $state<SheetTab>(rememberedTab);

  let linkError = $state<string | null>(null);

  $effect.pre(() => {
    if (requested) {
      player = requested;
    } else {
      linkError = null;
    }
  });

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

  function choose(next: SheetTab) {
    tab = next;
    rememberedTab = next;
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

<Sheet open={requested !== null} labelledBy="{id}-title" {onclose}>
  {#if player && stats}
    <div class="body">
      <header>
        <div class="heading">
          <p class="relation {player.relation}">{RELATIONS[player.relation]}</p>
          <h2 id="{id}-title">
            {#if player.clanTag && player.clanId !== null}
              <button type="button" class="clan" title="Open clan {player.clanTag}" onclick={() => player && onclan(player)}>
                [{player.clanTag}]
              </button>
            {:else if player.clanTag}
              <span class="clan">[{player.clanTag}]</span>
            {/if}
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
        <IconButton icon="close" label="Close player details" autofocus onclick={onclose} />
      </header>

      {#if tabbed}
        <TabList label="Player details" tabs={TABS} value={tab} idPrefix={id} onchange={choose} />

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

      {#if player.relation === "me" && player.ship}
        <button type="button" class="log-link" onclick={onshiplog}>
          <Icon name="ship" />
          <span>Open the ship log</span>
          <span class="log-hint">Records, accuracy and every battle this session</span>
        </button>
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
</Sheet>

<style>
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

  button.clan {
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    cursor: pointer;
    transition: color var(--duration-fast) var(--ease-out);
  }

  button.clan:hover {
    color: var(--text);
    text-decoration: underline;
    text-decoration-thickness: 1px;
    text-underline-offset: 0.2em;
  }

  .log-link {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 2px var(--space-2);
    align-items: center;
    padding: var(--space-3);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: none;
    font-size: var(--fs-md);
    text-align: left;
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--ease-out);
  }

  .log-link:hover {
    background: var(--surface-hover);
  }

  .log-hint {
    grid-column: 2;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .ship {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-md);
  }

  .class-name {
    margin-left: var(--space-1);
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
