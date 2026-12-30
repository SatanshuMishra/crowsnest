<script lang="ts">
  import LogPanel from "./LogPanel.svelte";
  import { formatInteger, formatWinRate } from "../../lib/format";
  import { accuracy, weaponRows } from "../../lib/shipLog";
  import type { ShipSheet } from "../../lib/types";

  interface Props {
    sheet: ShipSheet;
  }

  let { sheet }: Props = $props();

  const weapons = $derived(weaponRows(sheet.record.weapons));
</script>

{#if weapons.length > 0}
  <LogPanel title="Armament">
    <table>
      <thead>
        <tr>
          <th scope="col"><span class="visually-hidden">Weapon</span></th>
          <th scope="col" class="end">Shots</th>
          <th scope="col" class="end">Hits</th>
          <th scope="col" class="end">Accuracy</th>
          <th scope="col" class="end">Frags</th>
          <th scope="col" class="end" title="Most frags with this weapon in one battle">Best</th>
        </tr>
      </thead>
      <tbody>
        {#each weapons as weapon (weapon.kind)}
          <tr>
            <th scope="row">{weapon.name}</th>
            <td class="end num quiet">{formatInteger(weapon.shots)}</td>
            <td class="end num quiet">{formatInteger(weapon.hits)}</td>
            <td class="end num">{formatWinRate(accuracy(weapon))}</td>
            <td class="end num">{formatInteger(weapon.frags)}</td>
            <td class="end num">{formatInteger(weapon.bestFrags)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </LogPanel>
{/if}
