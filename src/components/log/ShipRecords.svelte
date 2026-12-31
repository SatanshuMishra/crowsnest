<script lang="ts">
  import LogPanel from "./LogPanel.svelte";
  import { formatCompact, formatDamage, formatInteger, formatXp, MISSING } from "../../lib/format";
  import { setThisSession } from "../../lib/shipLog";
  import type { AccountBestKind, ShipSheet } from "../../lib/types";

  interface Props {
    sheet: ShipSheet;
  }

  let { sheet }: Props = $props();

  interface Row {
    key: AccountBestKind;
    name: string;
    format: (value: number | null | undefined) => string;
    from: "damage" | "frags" | "planes" | "xp" | null;
  }

  const ROWS: readonly Row[] = [
    { key: "maxDamage", name: "Damage", format: formatDamage, from: "damage" },
    { key: "maxFrags", name: "Frags", format: formatInteger, from: "frags" },
    { key: "maxPlanes", name: "Planes shot down", format: formatInteger, from: "planes" },
    { key: "maxXp", name: "Experience", format: formatXp, from: "xp" },
    { key: "maxSpotting", name: "Spotting damage", format: formatDamage, from: null },
    { key: "maxPotential", name: "Potential damage", format: formatCompact, from: null },
    { key: "maxShipsSpotted", name: "Ships spotted", format: formatInteger, from: null },
  ];
</script>

<LogPanel title="Records in one battle">
  <table>
    <thead>
      <tr>
        <th scope="col"><span class="visually-hidden">Record</span></th>
        <th scope="col" class="end">This ship</th>
        <th scope="col" class="end">Any ship</th>
      </tr>
    </thead>
    <tbody>
      {#each ROWS as row (row.key)}
        {const best = $derived(sheet.accountBests[row.key])}
        {const fresh = $derived(row.from !== null && setThisSession(sheet, row.from))}
        <tr>
          <th scope="row">{row.name}{#if fresh}<span class="fresh">New this session</span>{/if}</th>
          <td class="end num value">{row.format(sheet.record[row.key])}</td>
          <td class="end best">
            {#if best}
              {#if best.ship}<span class="holder">{best.ship}</span>{/if}
              <span class="num">{row.format(best.value)}</span>
            {:else}
              {MISSING}
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</LogPanel>

<style>
  .value {
    font-weight: var(--weight-strong);
  }

  .fresh {
    margin-left: var(--space-2);
    color: var(--success);
    font-size: var(--fs-xs);
  }

  .best {
    color: var(--text-muted);
  }

  .holder {
    margin-right: var(--space-1);
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }
</style>
