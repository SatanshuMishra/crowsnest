<script lang="ts">
  import { untrack } from "svelte";
  import { createPlan, setPlanSetup } from "../../lib/chart/actions";
  import { chartCatalog, sideOfTeam, startSide, type ChartMode, type CompassSide } from "../../lib/chart/catalog.svelte";
  import { playableOrigin } from "../../lib/chart/geometry";
  import { mapImage } from "../../lib/chart/map-art";
  import { colorVar } from "../../lib/chart/menus";
  import { overlays } from "../../lib/chart/overlays.svelte";
  import { chart } from "../../lib/chart/store.svelte";
  import type { ChartMap, Plan, Team } from "../../lib/chart/types";
  import Button from "../ui/Button.svelte";
  import ChartDialog from "./ChartDialog.svelte";
  import ChartIcon from "./ChartIcon.svelte";

  const TEAMS: readonly Team[] = [0, 1];
  const DOT = " · ";
  const FALLBACK_MODE = "cvc_domination";
  const id = $props.id();

  let search = $state<HTMLInputElement>();
  let grid = $state<HTMLUListElement>();
  let query = $state("");
  let mapId = $state("");
  let modeId = $state("");
  let team = $state<Team>(0);
  let groupId = $state("");
  let name = $state("");
  let seen = $state.raw<ReadonlySet<string>>(new Set());

  const request = $derived(overlays.mapPicker);
  const editing = $derived<Plan | null>(request?.planId ? (chart.library.plans[request.planId] ?? null) : null);
  const maps = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    return chartCatalog.maps.filter((map) => !needle || map.name.toLowerCase().includes(needle));
  });
  const map = $derived(chartCatalog.maps.length ? chartCatalog.mapById(mapId) : null);
  const modes = $derived(chartCatalog.modesOf(map));
  const mode = $derived(firstPlayable(modes, modeId));
  const sides = $derived(map ? TEAMS.map((entry) => startSide(map, mode, entry)) : [null, null]);
  const ourSide = $derived(sides[team] ?? null);
  const defaultName = $derived(map ? `${map.name}${DOT}${ourSide ? sideLabel(ourSide) : mode.label}` : "");

  function firstPlayable(list: readonly ChartMode[], wanted: string): ChartMode {
    return list.find((entry) => entry.id === wanted) ?? list.find((entry) => !entry.unseen) ?? list[0] ?? chartCatalog.modeOf(null, null);
  }

  function sideLabel(side: CompassSide): string {
    return side.charAt(0).toUpperCase() + side.slice(1);
  }

  function capCount(entry: ChartMode): string {
    const caps = entry.caps.filter((cap) => !cap.base).length;
    const bases = entry.caps.filter((cap) => cap.base).length;
    if (entry.family === "free") return "No caps";
    if (entry.unseen) return "No cap layout yet";
    if (bases) return `${bases} ${bases === 1 ? "base" : "bases"}${caps ? `, ${caps} ${caps === 1 ? "cap" : "caps"}` : ""}`;
    return `${caps} ${caps === 1 ? "cap" : "caps"}`;
  }

  function tileMeta(entry: ChartMap): string {
    const layouts = chartCatalog.seenModeCount(entry);
    return `${entry.km} km${layouts ? `${DOT}${layouts} ${layouts === 1 ? "layout" : "layouts"}` : ""}`;
  }

  $effect(() => {
    const next = overlays.mapPicker;
    if (!next) return;
    untrack(() => {
      const source = next.planId ? (chart.library.plans[next.planId] ?? null) : null;
      const battle = chart.ui.battle;
      const current = chart.plan;
      query = "";
      name = "";
      mapId = source?.mapId ?? battle?.mapId ?? current?.mapId ?? chartCatalog.maps[0]?.id ?? "";
      modeId = source?.modeId ?? battle?.modeId ?? current?.modeId ?? FALLBACK_MODE;
      team = source?.team ?? 0;
      groupId =
        chart.library.groups.find((group) => current && group.planIds.includes(current.id))?.id ??
        chart.library.groups[0]?.id ??
        "";
      requestAnimationFrame(() => grid?.querySelector("[aria-selected='true']")?.scrollIntoView({ block: "nearest" }));
    });
  });

  function close(): void {
    overlays.mapPicker = null;
  }

  function choose(next: ChartMap): void {
    mapId = next.id;
    const list = chartCatalog.modesOf(next);
    const same = list.find((entry) => entry.id === modeId);
    if (!same || same.unseen) modeId = (list.find((entry) => !entry.unseen) ?? same ?? list[0])?.id ?? modeId;
  }

  function confirm(): void {
    if (!map) return;
    if (editing) setPlanSetup(editing.id, { mapId: map.id, modeId: mode.id, team });
    else createPlan({ name: name.trim() || defaultName, mapId: map.id, modeId: mode.id, team, groupId });
    close();
  }

  function ongridkey(event: KeyboardEvent): void {
    if (event.key === "Enter") {
      event.preventDefault();
      confirm();
      return;
    }
    const tiles = Array.from(grid?.querySelectorAll<HTMLElement>("[data-map]") ?? []);
    const columns = Math.max(1, Math.round((grid?.clientWidth ?? 1) / (tiles[0]?.offsetWidth || 1)));
    const steps: Record<string, number> = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: columns, ArrowUp: -columns };
    const delta = steps[event.key];
    if (delta === undefined) return;
    event.preventDefault();
    const index = maps.findIndex((entry) => entry.id === mapId);
    const next = maps[Math.min(maps.length - 1, Math.max(0, index + delta))];
    if (!next) return;
    choose(next);
    requestAnimationFrame(() => grid?.querySelector<HTMLElement>(`[data-map="${next.id}"]`)?.focus());
  }

  function revealOnSight(entryId: string) {
    return (node: HTMLElement) => {
      const observer = new IntersectionObserver(
        (entries) => {
          if (!entries.some((entry) => entry.isIntersecting)) return;
          seen = new Set([...seen, entryId]);
          observer.disconnect();
        },
        { root: grid ?? null, rootMargin: "160px" },
      );
      observer.observe(node);
      return () => observer.disconnect();
    };
  }
</script>

{#snippet art(entry: ChartMap, large: boolean)}
  <span class={["map-art", { large }]}>
    {#await mapImage(entry.id, "water") then src}
      {#if src}<img {src} alt="" />{/if}
    {/await}
    {#await mapImage(entry.id, "land") then src}
      {#if src}<img {src} alt="" />{/if}
    {/await}
  </span>
{/snippet}

{#if request}
  <ChartDialog
    title={editing ? "Change map" : "New plan"}
    width="var(--map-picker-width)"
    height="var(--map-picker-height)"
    onclose={close}
    focus={() => search}
  >
    <div class="body">
      <section class="browser" aria-label="Maps">
        <div class="tools">
          <div class="search-field">
            <ChartIcon name="search" size={16} />
            <input bind:this={search} bind:value={query} type="search" placeholder="Search maps" aria-label="Search maps" />
          </div>
        </div>
        <ul bind:this={grid} class="grid" role="listbox" aria-label="Maps">
          {#each maps as entry (entry.id)}
            <li
              class="tile"
              role="option"
              aria-selected={entry.id === map?.id}
              tabindex={entry.id === map?.id ? 0 : -1}
              data-map={entry.id}
              onclick={() => choose(entry)}
              onkeydown={ongridkey}
              {@attach revealOnSight(entry.id)}
            >
              {#if seen.has(entry.id)}
                {@render art(entry, false)}
              {:else}
                <span class="map-art"></span>
              {/if}
              <span class="map-name">{entry.name}</span>
              <span class="map-meta num">{tileMeta(entry)}</span>
            </li>
          {:else}
            <li class="empty" role="presentation">
              {query.trim() ? `No map matches “${query.trim()}”.` : "No maps to show."}
            </li>
          {/each}
        </ul>
      </section>
      <section class="detail" aria-live="polite" aria-label="Chosen map">
        {#if map}
          {const size = $derived(map.imageKm)}
          {const origin = $derived(playableOrigin(map))}
          <div class="preview">
            {@render art(map, true)}
            <svg viewBox="0 0 {size} {size}" class="layout" aria-hidden="true">
              {#if origin > 0}
                <rect
                  x={origin}
                  y={origin}
                  width={map.km}
                  height={map.km}
                  class="frame"
                  vector-effect="non-scaling-stroke"
                />
              {/if}
              {#each mode.caps as cap, index (index)}
                {const side = $derived(sideOfTeam(cap.team, team))}
                {const tone = $derived(side === "neutral" ? "var(--plan-cap)" : colorVar(side))}
                <circle
                  cx={cap.x}
                  cy={cap.y}
                  r={cap.r}
                  fill="color-mix(in srgb, {tone} 16%, transparent)"
                  stroke={tone}
                  stroke-width="1.5"
                  vector-effect="non-scaling-stroke"
                />
                {#if !cap.base}
                  <text
                    x={cap.x}
                    y={cap.y}
                    font-size={size / 22}
                    text-anchor="middle"
                    dominant-baseline="central"
                    fill={tone}
                    class="cap-letter">{cap.letter}</text
                  >
                {/if}
              {/each}
            </svg>
          </div>
          <h3 class="title">{map.name}</h3>
          <p class="meta num">
            {map.km} by {map.km} km{map.imageKm !== map.km ? ` battle area inside a ${map.imageKm} km map` : ""}
          </p>
          <fieldset class="modes">
            <legend>Layout</legend>
            {#each modes as entry (entry.id)}
              <label class={["mode", { unseen: entry.unseen }]}>
                <input type="radio" name="{id}-mode" value={entry.id} checked={entry.id === mode.id} onchange={() => (modeId = entry.id)} />
                <span class="mode-name">{entry.label}</span>
                <span class="mode-meta">{capCount(entry)}</span>
              </label>
            {/each}
          </fieldset>
          {#if sides[0]}
            <div class="field">
              <span class="field-label" id="{id}-start">We start</span>
              <div class="segmented" role="group" aria-labelledby="{id}-start">
                {#each TEAMS as entry (entry)}
                  {const side = $derived(sides[entry])}
                  <button type="button" aria-pressed={team === entry} onclick={() => (team = entry)}>
                    {side ? sideLabel(side) : `Team ${entry + 1}`}
                  </button>
                {/each}
              </div>
            </div>
          {/if}
          {#if !editing}
            <label class="field">
              <span class="field-label">Name</span>
              <input type="text" bind:value={name} placeholder={defaultName} />
            </label>
            <label class="field">
              <span class="field-label">Group</span>
              <select bind:value={groupId}>
                {#each chart.library.groups as group (group.id)}
                  <option value={group.id}>{group.name}</option>
                {/each}
              </select>
            </label>
          {/if}
        {:else}
          <p class="meta">Choose a map on the left.</p>
        {/if}
      </section>
    </div>
    <footer class="foot">
      <p class="note">Crowsnest knows the caps of most layouts and learns more from your replays. A layout with no caps yet shows the map alone.</p>
      <Button variant="primary" size="sm" disabled={!map} onclick={confirm}>{editing ? "Apply" : "Create plan"}</Button>
      <Button size="sm" onclick={close}>Cancel</Button>
    </footer>
  </ChartDialog>
{/if}

<style>
  .body {
    display: grid;
    flex: 1;
    grid-template-columns: minmax(0, 1fr) 20rem;
    min-height: 0;
  }

  .browser {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--border);
  }

  .tools {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
  }

  .search-field {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-2);
    min-height: 30px;
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    color: var(--text-muted);
  }

  .search-field:focus-within {
    outline: 2px solid var(--focus);
    outline-offset: -1px;
    border-color: transparent;
  }

  .search-field input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
    color: var(--text);
    font-size: var(--fs-sm);
  }

  .grid {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(auto-fill, minmax(7.5rem, 1fr));
    align-content: start;
    gap: var(--space-3) var(--space-2);
    margin: 0;
    padding: 0 var(--space-4) var(--space-4);
    overflow-y: auto;
    list-style: none;
  }

  .tile {
    display: grid;
    gap: 2px;
    padding: var(--space-1);
    border-radius: var(--radius-md);
    cursor: pointer;
    outline-offset: 0;
  }

  .tile:hover {
    background: var(--surface-hover);
  }

  .tile[aria-selected="true"] {
    background: var(--surface-hover);
    box-shadow: 0 0 0 1.5px var(--text) inset;
  }

  .map-art {
    position: relative;
    display: block;
    aspect-ratio: 1;
    overflow: hidden;
    border-radius: var(--radius-sm);
    background: var(--board-bg);
  }

  .map-art img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    filter: saturate(0.6);
  }

  .map-art.large img {
    filter: none;
  }

  .map-name {
    overflow: hidden;
    font-size: var(--fs-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tile[aria-selected="true"] .map-name {
    font-weight: var(--weight-strong);
  }

  .map-meta {
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  .empty {
    grid-column: 1 / -1;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .detail {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-height: 0;
    padding: var(--space-4);
    overflow-y: auto;
  }

  .preview {
    position: relative;
    flex: none;
    align-self: center;
    width: min(100%, 42vh);
  }

  .layout {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    font-family: var(--font-display);
  }

  .frame {
    fill: none;
    stroke: var(--plan-cap);
    stroke-opacity: 0.6;
    stroke-dasharray: 4 3;
  }

  .cap-letter {
    font-weight: var(--weight-strong);
  }

  .title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-weight: var(--weight-strong);
  }

  .meta {
    margin: calc(var(--space-3) * -1) 0 0;
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .modes {
    display: grid;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    margin-bottom: var(--space-1);
    padding: 0;
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .mode {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 30px;
    border-bottom: 1px solid var(--border);
    font-size: var(--fs-sm);
    cursor: pointer;
  }

  .mode:last-child {
    border-bottom: 0;
  }

  .mode input {
    margin: 0;
    accent-color: var(--accent);
  }

  .mode-name {
    flex: 1;
  }

  .mode.unseen .mode-name {
    color: var(--text-muted);
  }

  .mode-meta {
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  .field {
    display: grid;
    gap: var(--space-1);
    margin: 0;
  }

  .field-label {
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .field input,
  .field select {
    width: 100%;
    min-height: 30px;
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg);
    font-size: var(--fs-sm);
  }

  .segmented {
    display: inline-flex;
    justify-self: start;
    padding: 2px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
  }

  .segmented button {
    min-height: 26px;
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    font-weight: var(--weight-medium);
    cursor: pointer;
  }

  .segmented button:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .segmented button[aria-pressed="true"] {
    background: var(--accent);
    color: var(--accent-contrast);
  }

  .foot {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-5);
    border-top: 1px solid var(--border);
  }

  .note {
    flex: 1;
    margin: 0;
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }
</style>
