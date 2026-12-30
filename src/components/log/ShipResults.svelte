<script lang="ts">
  import LogPanel from "./LogPanel.svelte";
  import { formatInteger, formatWinRate } from "../../lib/format";
  import { share } from "../../lib/shipLog";
  import type { ShipSheet } from "../../lib/types";

  interface Props {
    sheet: ShipSheet;
  }

  let { sheet }: Props = $props();

  const battles = $derived(sheet.lines.all?.battles ?? 0);
  const rows = $derived([
    { name: "Won", count: sheet.record.wins },
    { name: "Lost", count: sheet.record.losses },
    { name: "Drawn", count: sheet.record.draws },
    { name: "Survived", count: sheet.record.survived },
    { name: "Won and survived", count: sheet.record.survivedWins },
  ]);
</script>

<LogPanel title="Results">
  <table>
    <thead>
      <tr>
        <th scope="col"><span class="visually-hidden">Result</span></th>
        <th scope="col" class="end">Battles</th>
        <th scope="col" class="end">Share</th>
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row.name)}
        <tr>
          <th scope="row">{row.name}</th>
          <td class="end num">{formatInteger(row.count)}</td>
          <td class="end num quiet">{formatWinRate(share(row.count, battles))}</td>
        </tr>
      {/each}
    </tbody>
  </table>
</LogPanel>
