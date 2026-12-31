<script lang="ts">
  import StatCell from "../monitor/StatCell.svelte";
  import type { ColumnHelpTip } from "../../lib/columnHelp.svelte";
  import { SCOPES, offers, plainStatName, scopeHelp, scopeLabel, statHelp, statShort } from "../../lib/columns";
  import { placeBeside } from "../../lib/popover";
  import { SAMPLE_TEAM } from "../../lib/sample";
  import { columnValue, playerLines } from "../../lib/team";
  import { isTierable, statTier } from "../../lib/tiers";
  import type { Settings } from "../../lib/types";

  interface Props {
    tip: ColumnHelpTip;
    settings: Settings;
  }

  let { tip, settings }: Props = $props();

  const EDGE_MARGIN = 16;
  const GAP = 8;
  const players = SAMPLE_TEAM.slice(0, 3);

  const topic = $derived(tip.open?.topic ?? null);
  const kind = $derived(topic?.type === "stat" ? topic.kind : null);
  const scopes = $derived(kind ? SCOPES.filter((scope) => offers(scope, kind)) : []);
  const renamed = $derived(kind !== null && statShort(kind) !== plainStatName(kind));

  function place(node: HTMLElement) {
    const anchor = tip.open?.anchor;
    if (!anchor) {
      return;
    }
    const scroller = anchor.closest<HTMLElement>("[data-scroll-root]");
    const rect = anchor.getBoundingClientRect();
    const spot = placeBeside(
      rect,
      {
        width: window.innerWidth,
        height: window.innerHeight,
        top: scroller?.getBoundingClientRect().top ?? 0,
        margin: EDGE_MARGIN,
      },
      { width: node.offsetWidth, height: node.offsetHeight },
      GAP,
    );
    node.style.top = `${spot.top}px`;
    node.style.left = `${spot.left}px`;
    node.style.visibility = "visible";
    scroller?.addEventListener("scroll", tip.clear, { passive: true });
    window.addEventListener("resize", tip.clear);
    return () => {
      scroller?.removeEventListener("scroll", tip.clear);
      window.removeEventListener("resize", tip.clear);
    };
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && tip.open !== null) {
      event.preventDefault();
      tip.clear();
    }
  }
</script>

<svelte:window {onkeydown} />

{#if topic}
  <div
    class="popover"
    id={tip.id}
    role="tooltip"
    onmouseenter={tip.stay}
    onmouseleave={tip.leave}
    onpointerdown={tip.clear}
    {@attach place}
  >
    {#if topic.type === "scope"}
      <p class="title">{scopeLabel(topic.scope)}</p>
      <p>{scopeHelp(topic.scope)}</p>
    {:else if kind}
      <div class="head">
        <p class="title">{plainStatName(kind)}</p>
        {#if renamed}<p class="short">{statShort(kind)} in the table</p>{/if}
      </div>
      <p>{statHelp(kind)}</p>
      <table>
        <caption>For example</caption>
        <thead>
          <tr>
            <th scope="col"><span class="visually-hidden">Player</span></th>
            {#each scopes as scope (scope)}<th scope="col" class="end">{scopeLabel(scope)}</th>{/each}
          </tr>
        </thead>
        <tbody>
          {#each players as player (player.name)}
            {const lines = $derived(playerLines(player.stats, false))}
            <tr>
              <th scope="row">{player.name}</th>
              {#each scopes as scope (scope)}
                {const value = $derived(lines ? columnValue({ scope, kind }, lines) : null)}
                {const rated = $derived(isTierable(scope, kind))}
                <StatCell
                  {kind}
                  label="{plainStatName(kind)}, {scopeLabel(scope)}"
                  {value}
                  {rated}
                  tier={rated ? statTier(kind, value, player.expected) : null}
                  colored={settings.coloredValues}
                />
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
{/if}

<style>
  .popover {
    position: fixed;
    z-index: 30;
    display: grid;
    gap: var(--space-2);
    width: min(var(--help-width), calc(100vw - var(--space-6)));
    padding: var(--space-3);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
    box-shadow: var(--shadow-pop);
    font-size: var(--fs-md);
    visibility: hidden;
    animation: popover-in var(--duration-fast) var(--ease-out);
  }

  @keyframes popover-in {
    from {
      opacity: 0;
    }
  }

  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-3);
  }

  p {
    margin: 0;
  }

  .title {
    font-weight: var(--weight-strong);
  }

  .short {
    color: var(--text-muted);
    font-size: var(--fs-sm);
    white-space: nowrap;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--fs-sm);
  }

  caption {
    padding-top: var(--space-1);
    color: var(--text-muted);
    font-size: var(--fs-xs);
    text-align: left;
  }

  th {
    height: 26px;
    padding: 0;
    border-bottom: 1px solid var(--border);
    font-weight: var(--weight-regular);
    text-align: left;
    white-space: nowrap;
  }

  thead th {
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  th.end {
    padding-left: var(--space-3);
    padding-right: var(--cell-pad);
    text-align: right;
  }

  tbody tr:last-child > :global(*) {
    border-bottom: 0;
  }
</style>
