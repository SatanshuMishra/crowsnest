<script lang="ts">
  import { formatStat, type StatKind } from "../../lib/format";
  import { ratedInShip, sessionChange } from "../../lib/shipLog";
  import { lineValue, type LineKind } from "../../lib/team";
  import { statTier, tierColor, tierName } from "../../lib/tiers";
  import type { ExpectedStats, Settings, ShipSheet } from "../../lib/types";

  interface Props {
    sheet: ShipSheet;
    expected: ExpectedStats | null;
    rated: boolean;
    settings: Settings;
  }

  let { sheet, expected, rated, settings }: Props = $props();

  const FIGURES: ReadonlyArray<{ kind: LineKind; name: string }> = [
    { kind: "personalRating", name: "Personal rating" },
    { kind: "winRate", name: "Win rate" },
    { kind: "damage", name: "Average damage" },
    { kind: "frags", name: "Average frags" },
    { kind: "xp", name: "Average experience" },
    { kind: "survival", name: "Survival rate" },
    { kind: "battles", name: "Battles" },
  ];

  const COLOURED: ReadonlySet<StatKind> = new Set<StatKind>(["personalRating", "winRate"]);

  const shown = $derived(
    FIGURES.filter((figure) => sheet.lines.all && lineValue(sheet.lines.all, figure.kind) !== null).filter(
      (figure) => rated || figure.kind !== "personalRating",
    ),
  );

  function expectedValue(kind: StatKind): number | null {
    if (!rated || expected === null) {
      return null;
    }
    return kind === "damage" ? expected.damage : kind === "frags" ? expected.frags : kind === "winRate" ? expected.winRate : null;
  }
</script>

<div class="figures">
  <dl>
    {#each shown as figure (figure.kind)}
      {const value = $derived(sheet.lines.all ? lineValue(sheet.lines.all, figure.kind) : null)}
      {const tier = $derived(rated && ratedInShip(figure.kind) ? statTier(figure.kind, value, expected) : null)}
      {const change = $derived(sessionChange(figure.kind, sheet))}
      {const usual = $derived(expectedValue(figure.kind))}
      <div title={tier ? tierName(tier) : undefined}>
        <dt>{figure.name}</dt>
        <dd class="value num" style:color={settings.coloredValues && tier && COLOURED.has(figure.kind) ? tierColor(tier) : undefined}>
          {#key value}<span class="tick">{formatStat(figure.kind, value)}</span>{/key}{#if tier}<span class="visually-hidden">, {tierName(tier)}</span>{/if}
        </dd>
        {#if change}
          <dd class="change num {change.effect}">{change.text} <span>this session</span></dd>
        {/if}
        {#if usual !== null}
          <dd class="usual num">Expected {formatStat(figure.kind, usual)}</dd>
        {/if}
      </div>
    {/each}
  </dl>
</div>

<style>
  .figures {
    container-type: inline-size;
  }

  dl {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--space-4);
    margin: 0;
    padding: var(--space-4) 0;
    border-block: 1px solid var(--border);
  }

  @container (min-width: 54rem) {
    dl {
      grid-template-columns: none;
      grid-auto-flow: column;
      grid-auto-columns: minmax(0, 1fr);
    }
  }

  dl > div {
    display: grid;
    align-content: start;
    gap: 2px;
  }

  dt {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  dd {
    margin: 0;
    font-size: var(--fs-sm);
  }

  .value {
    font-family: var(--font-display);
    font-size: var(--fs-2xl);
    font-weight: var(--weight-strong);
    letter-spacing: var(--tracking-display);
    line-height: 1.2;
  }

  .tick {
    display: inline-block;
    animation: tick var(--duration-base) var(--ease-out);
  }

  @keyframes tick {
    from {
      opacity: 0;
      translate: 0 0.25em;
    }
  }

  .change span,
  .usual {
    color: var(--text-muted);
  }

  .better {
    color: var(--success);
  }

  .worse {
    color: var(--danger);
  }
</style>
