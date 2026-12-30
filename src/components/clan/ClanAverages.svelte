<script lang="ts">
  import { summarizeClan } from "../../lib/clan";
  import { formatStat, placeholderFor, type StatKind } from "../../lib/format";
  import { averageName, coverageLabel } from "../../lib/team";
  import { personalRatingTier, tierColor, tierName, winRateTier, type Tier } from "../../lib/tiers";
  import type { ClanMember, Settings } from "../../lib/types";

  interface Props {
    members: ClanMember[] | null;
    settings: Settings;
  }

  let { members, settings }: Props = $props();

  interface Figure {
    kind: StatKind;
    name: string;
    value: number | null;
    tier: Tier | null;
  }

  const summary = $derived(summarizeClan(members ?? [], settings.teamAverage));
  const method = $derived(averageName(settings.teamAverage));
  const figures = $derived<Figure[]>([
    {
      kind: "personalRating",
      name: "Personal rating",
      value: summary.averages.personalRating,
      tier: personalRatingTier(summary.averages.personalRating),
    },
    { kind: "winRate", name: "Win rate", value: summary.averages.winRate, tier: winRateTier(summary.averages.winRate) },
    { kind: "damage", name: "Damage", value: summary.averages.avgDamage, tier: null },
    { kind: "frags", name: "Frags", value: summary.averages.avgFrags, tier: null },
    { kind: "xp", name: "Experience", value: summary.averages.avgXp, tier: null },
    { kind: "battles", name: "Battles", value: summary.averages.battles, tier: null },
  ]);
  const rating = $derived(summary.rated < summary.withStats);
</script>

<section aria-label="Clan averages" aria-busy={members === null || undefined}>
  <dl>
    {#each figures as figure (figure.kind)}
      <div title={figure.tier ? `${figure.name}: ${tierName(figure.tier)}` : undefined}>
        <dt>{figure.name}</dt>
        <dd class="num" style:color={settings.coloredValues && figure.tier ? tierColor(figure.tier) : undefined}>
          {#if members === null || (figure.kind === "personalRating" && figure.value === null && rating)}
            <span class="skeleton"><span>{placeholderFor(figure.kind)}</span></span>
          {:else}
            {formatStat(figure.kind, figure.value)}{#if figure.tier}<span class="visually-hidden">, {tierName(figure.tier)}</span>{/if}
          {/if}
        </dd>
      </div>
    {/each}
  </dl>
  <p title={method}>
    {#if members === null}
      Asking Wargaming for this clan
    {:else}
      {coverageLabel(summary)} · {settings.teamAverage}{rating ? ` · personal rating from ${summary.rated} so far` : ""}
    {/if}
  </p>
</section>

<style>
  section {
    display: grid;
    gap: var(--space-2);
    padding: var(--space-3) 0;
    border-block: 1px solid var(--border);
  }

  dl {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3) var(--space-5);
    margin: 0;
  }

  dl > div {
    display: grid;
    gap: 2px;
  }

  dt,
  p {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  dd {
    margin: 0;
    font-size: var(--fs-lg);
    font-weight: var(--weight-strong);
  }

  p {
    margin: 0;
  }

  .skeleton {
    display: inline-block;
    border-radius: 2px;
    background: var(--skeleton, var(--surface-hover));
    animation: pulse calc(var(--duration-base) * 4) var(--ease-out) infinite alternate;
  }

  .skeleton span {
    visibility: hidden;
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
