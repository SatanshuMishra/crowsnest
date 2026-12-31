<script lang="ts">
  import LogPanel from "./LogPanel.svelte";
  import StatCell from "../monitor/StatCell.svelte";
  import { plainStatName, statName } from "../../lib/columns";
  import { averageRows, ratedInShip } from "../../lib/shipLog";
  import { lineValue, sheetSplits, splitNote } from "../../lib/team";
  import { isTierable, statTier } from "../../lib/tiers";
  import type { ExpectedStats, Settings, ShipSheet, StatLine } from "../../lib/types";

  interface Props {
    sheet: ShipSheet;
    expected: ExpectedStats | null;
    rated: boolean;
    settings: Settings;
  }

  let { sheet, expected, rated, settings }: Props = $props();

  interface Column {
    id: string;
    name: string;
    title: string;
    line: StatLine | null;
    own: boolean;
  }

  const columns = $derived<Column[]>([
    ...sheetSplits(sheet.mode)
      .filter((split) => split.id === "all" || sheet.lines[split.id] !== null)
      .map((split) => ({
        id: split.id,
        name: split.name,
        title: `${split.title} in this ship`,
        line: sheet.lines[split.id],
        own: true,
      })),
    { id: "account", name: "Account", title: "Every ship on your account", line: sheet.account, own: false },
  ]);
  const rows = $derived(averageRows(sheet.lines.all).filter((kind) => rated || kind !== "personalRating"));
</script>

<LogPanel title="Per battle">
  <table>
    <thead>
      <tr>
        <th scope="col"><span class="visually-hidden">Statistic</span></th>
        {#each columns as column (column.id)}
          <th scope="col" class="end" title={column.title}>{column.name}</th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as kind (kind)}
        <tr>
          <th scope="row">{plainStatName(kind)}</th>
          {#each columns as column (column.id)}
            {const value = $derived(column.line ? lineValue(column.line, kind) : null)}
            <StatCell
              {kind}
              label="{statName(kind)}, {column.name}"
              {value}
              tier={rated ? statTier(kind, value, column.own ? expected : null) : null}
              rated={rated && (column.own ? ratedInShip(kind) : isTierable("account", kind))}
              colored={settings.coloredValues}
            />
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
  {#if splitNote(sheet.mode)}
    <p>{splitNote(sheet.mode)}</p>
  {/if}
</LogPanel>

<style>
  p {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }
</style>
