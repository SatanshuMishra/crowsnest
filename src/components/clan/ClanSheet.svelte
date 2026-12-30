<script module lang="ts">
  let latestVisit = Date.now();

  function newVisit(): number {
    latestVisit += 1;
    return latestVisit;
  }
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Button from "../ui/Button.svelte";
  import Icon from "../ui/Icon.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import Sheet from "../ui/Sheet.svelte";
  import ClanMembers from "./ClanMembers.svelte";
  import ClanAverages from "./ClanAverages.svelte";
  import { backend } from "../../lib/backend";
  import { dateLabel, withRatings, type ClanRef } from "../../lib/clan";
  import { wowsNumbersClanUrl, wowsNumbersUrl } from "../../lib/links";
  import type { ClanRatings, ClanReport, Settings } from "../../lib/types";

  interface Props {
    clan: ClanRef | null;
    settings: Settings;
    inBattle: ReadonlySet<string>;
    onback: (() => void) | null;
    onclose: () => void;
  }

  let { clan: requested, settings, inBattle, onback, onclose }: Props = $props();
  const id = $props.id();

  let clan = $state.raw<ClanRef | null>(null);
  let report = $state.raw<ClanReport | null>(null);
  let failure = $state<string | null>(null);
  let linkError = $state<string | null>(null);
  let attempt = $state(0);

  const about = $derived(report?.description.trim() ?? "");

  $effect.pre(() => {
    if (requested) {
      clan = requested;
    }
  });

  $effect(() => {
    const wanted = requested;
    void attempt;
    if (!wanted) {
      return;
    }
    const visit = newVisit();
    let current = true;
    let early: ClanRatings[] = [];
    untrack(() => {
      report = null;
      failure = null;
      linkError = null;
    });
    const listening = backend.onClanRatings((update) => {
      if (!current || update.clanId !== wanted.id) {
        return;
      }
      if (report) {
        report = withRatings(report, update);
      } else {
        early = [...early, update];
      }
    });
    listening
      .then(() => (current ? backend.clanReport(wanted.id, wanted.region, visit) : null))
      .then((found) => {
        if (current && found) {
          report = early.reduce(withRatings, found);
        }
      })
      .catch((error: unknown) => {
        if (current) {
          failure = String(error);
        }
      });
    return () => {
      current = false;
      void backend.leaveClan(visit);
      void listening.then((stop) => stop());
    };
  });

  async function follow(url: string) {
    linkError = null;
    try {
      await openUrl(url);
    } catch (error) {
      linkError = `The link could not be opened: ${String(error)}`;
    }
  }
</script>

<Sheet open={requested !== null} labelledBy="{id}-title" width="wide" {onclose}>
  {#if clan}
    <div class="body">
      <header>
        {#if onback}
          <IconButton icon="back" label="Back to the player" onclick={onback} />
        {/if}
        <div class="heading">
          <h2 id="{id}-title"><span class="tag">[{clan.tag}]</span> {report?.name ?? ""}</h2>
          {#if report}
            <p class="facts">
              <span>{report.members.length} {report.members.length === 1 ? "member" : "members"}</span>
              <span>Commander {report.leaderName}</span>
              <span>Founded {dateLabel(report.createdAt)}</span>
            </p>
          {/if}
        </div>
        <IconButton icon="close" label="Close clan" autofocus onclick={onclose} />
      </header>

      {#if failure}
        <div class="state" role="alert">
          <p><Icon name="error" /><span>This clan could not be loaded: {failure}</span></p>
          <Button onclick={() => (attempt += 1)}>Try again</Button>
        </div>
      {:else}
        {#if about}
          <details class="about">
            <summary>
              <span class="closed">{about}</span>
              <span class="cue">About</span>
            </summary>
            <p>{about}</p>
          </details>
        {/if}
        <ClanAverages members={report?.members ?? null} {settings} />
        <ClanMembers
          members={report?.members ?? null}
          {settings}
          {inBattle}
          onmember={(member) => clan && follow(wowsNumbersUrl(clan.region, member.accountId, member.name))}
        />
        <footer>
          <p>
            Random battles on the whole account, from Wargaming. Personal rating uses expected values from
            wows-numbers.com.
          </p>
          {#if report}
            <Button
              size="sm"
              onclick={() => report && follow(wowsNumbersClanUrl(report.region, report.id, report.tag, report.name))}
            >
              wows-numbers.com
              <Icon name="external" size={14} />
              <span class="visually-hidden">(opens in your browser)</span>
            </Button>
          {/if}
        </footer>
      {/if}
      {#if linkError}
        <p class="link-error" role="alert">{linkError}</p>
      {/if}
    </div>
  {/if}
</Sheet>

<style>
  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-height: 100%;
    padding: var(--space-5);
  }

  header {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
  }

  .heading {
    display: grid;
    flex: 1;
    gap: var(--space-1);
    min-width: 0;
  }

  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-weight: var(--weight-strong);
    letter-spacing: var(--tracking-display);
    overflow-wrap: anywhere;
  }

  .tag {
    color: var(--text-faint);
    font-weight: var(--weight-regular);
  }

  p {
    margin: 0;
  }

  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-2);
    color: var(--text-muted);
    font-size: var(--fs-md);
  }

  .facts span + span::before {
    content: "·" / "";
    margin-right: var(--space-2);
    color: var(--text-faint);
  }

  .about {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .about summary {
    display: flex;
    gap: var(--space-3);
    min-height: var(--target-min);
    align-items: center;
    border-radius: var(--radius-sm);
    list-style: none;
    cursor: pointer;
  }

  .closed {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cue {
    flex: none;
    color: var(--text);
    text-decoration: underline;
    text-decoration-color: var(--text-faint);
    text-underline-offset: 0.2em;
  }

  .about[open] .closed {
    display: none;
  }

  .about p {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }

  .state {
    display: grid;
    justify-items: start;
    gap: var(--space-3);
    font-size: var(--fs-md);
  }

  .state p {
    display: flex;
    gap: var(--space-2);
  }

  .state :global(svg) {
    flex: none;
    margin-top: 0.125em;
    color: var(--danger);
  }

  footer {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-4);
    margin-top: auto;
    padding-top: var(--space-2);
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .link-error {
    color: var(--danger);
    font-size: var(--fs-sm);
  }
</style>
