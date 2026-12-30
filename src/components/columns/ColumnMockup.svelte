<script lang="ts">
  import TeamTable from "../monitor/TeamTable.svelte";
  import { columnGroups, teamWidth, textScale } from "../../lib/columns";
  import { SAMPLE_ROWS } from "../../lib/sample";
  import type { Settings } from "../../lib/types";

  interface Props {
    settings: Settings;
  }

  let { settings }: Props = $props();

  const players = [...SAMPLE_ROWS];

  let room = $state(0);

  const natural = $derived(teamWidth(columnGroups(settings.columns), textScale(settings.textSize)));
  const zoom = $derived(room === 0 ? 1 : Math.min(1, room / natural));
</script>

<div role="img" aria-label="Example players with your columns" bind:clientWidth={room}>
  <div class="table" style:zoom inert>
    <TeamTable side="allies" title="Example players" {players} {settings} summary={false} stacked />
  </div>
</div>

<style>
  .table :global(thead) {
    position: static;
  }
</style>
