<script lang="ts">
  import { tick, untrack } from "svelte";
  import { rememberShip } from "../../lib/chart/actions";
  import { chartCatalog, nationName, roman } from "../../lib/chart/catalog.svelte";
  import { CLASSES } from "../../lib/chart/hulls";
  import { shipsWithRecent } from "../../lib/chart/menus";
  import { overlays } from "../../lib/chart/overlays.svelte";
  import { chart } from "../../lib/chart/store.svelte";
  import type { ChartShip, ShipClass } from "../../lib/chart/types";
  import type { ShipPickerRequest } from "../../lib/chart/ui-types";
  import { focusOnLeave } from "../../lib/modal";
  import { placePopover, type Placement } from "../../lib/popover";
  import ChartIcon from "./ChartIcon.svelte";
  import ClassGlyph from "./ClassGlyph.svelte";

  const CLASS_PLURAL: Readonly<Record<ShipClass, string>> = {
    dd: "destroyers",
    ca: "cruisers",
    bb: "battleships",
    cv: "carriers",
    ss: "submarines",
  };

  const MARGIN = 8;
  const GAP = 6;
  const id = $props.id();

  let panel = $state<HTMLDivElement>();
  let input = $state<HTMLInputElement>();
  let list = $state<HTMLUListElement>();
  let query = $state("");
  let cls = $state<ShipClass | null>(null);
  let active = $state(0);
  let placement = $state.raw<Placement | null>(null);
  let shownFor: ShipPickerRequest | null = null;
  let returnFocus: Element | null = null;

  const request = $derived(overlays.shipPicker);
  const found = $derived(
    shipsWithRecent(chartCatalog, {
      recentIds: query.trim() ? [] : chart.ui.recentShips,
      query,
      cls,
      recentLimit: 4,
      minTier: 10,
      limit: 60,
    }),
  );
  const current = $derived(Math.min(active, Math.max(0, found.ships.length - 1)));
  const optionId = (index: number): string => `${id}-ship-${index}`;

  function place(at: ShipPickerRequest["at"]): void {
    if (!panel) return;
    const width = panel.offsetWidth;
    const point = at ?? [(innerWidth - width) / 2, innerHeight / 4];
    placement = placePopover(
      { top: point[1] - GAP, bottom: point[1] + GAP, left: point[0], right: point[0] + width },
      { width: innerWidth, height: innerHeight, top: 0, margin: MARGIN },
      { width, height: panel.offsetHeight },
    );
  }

  function opened(next: ShipPickerRequest): void {
    if (shownFor === null) returnFocus = document.activeElement;
    shownFor = next;
    query = "";
    cls = next.cls;
    active = 0;
    placement = null;
    void tick().then(() => {
      if (shownFor !== next) return;
      place(next.at);
      return tick();
    }).then(() => {
      if (shownFor === next) input?.focus({ preventScroll: true });
    });
  }

  function closed(): void {
    if (shownFor === null) return;
    shownFor = null;
    const target = returnFocus;
    returnFocus = null;
    focusOnLeave(target)();
  }

  $effect(() => {
    const next = overlays.shipPicker;
    untrack(() => (next ? opened(next) : closed()));
  });

  $effect(() => {
    void current;
    void found;
    void tick().then(() => list?.querySelector(".active")?.scrollIntoView({ block: "nearest" }));
  });

  function dismiss(): void {
    overlays.shipPicker = null;
  }

  function pick(ship: ChartShip | undefined): void {
    const target = request;
    if (!ship || !target) return;
    dismiss();
    rememberShip(ship.id);
    target.onPick(ship.id);
  }

  function choose(next: ShipClass | null): void {
    cls = next;
    active = 0;
    input?.focus();
  }

  function oninput(): void {
    active = 0;
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === "ArrowDown") active = Math.min(found.ships.length - 1, current + 1);
    else if (event.key === "ArrowUp") active = Math.max(0, current - 1);
    else if (event.key === "Enter") pick(found.ships[current]);
    else return;
    event.preventDefault();
  }

  function shipIndexAt(target: EventTarget | null): number {
    const row = target instanceof Element ? target.closest<HTMLElement>("[data-ship]") : null;
    return row ? found.ships.findIndex((ship) => ship.id === row.dataset.ship) : -1;
  }

  $effect(() => {
    if (!request) return;
    const onoutside = (event: PointerEvent) => {
      if (event.target instanceof Node && panel?.contains(event.target)) return;
      dismiss();
    };
    const onescape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      dismiss();
    };
    addEventListener("pointerdown", onoutside, true);
    addEventListener("keydown", onescape, true);
    return () => {
      removeEventListener("pointerdown", onoutside, true);
      removeEventListener("keydown", onescape, true);
    };
  });
</script>

{#if request}
  <div
    bind:this={panel}
    class="popover"
    class:placed={placement !== null}
    style:left={placement ? `${placement.left}px` : undefined}
    style:top={placement && placement.top !== null ? `${placement.top}px` : undefined}
    style:bottom={placement && placement.bottom !== null ? `${placement.bottom}px` : undefined}
    style:max-height={placement ? `${placement.maxHeight}px` : undefined}
    role="dialog"
    aria-label="Choose a ship"
  >
    <div class="search-field">
      <ChartIcon name="search" size={16} />
      <input
        bind:this={input}
        bind:value={query}
        {oninput}
        {onkeydown}
        type="search"
        placeholder="Search {cls ? CLASS_PLURAL[cls] : 'ships'}"
        aria-label="Search ships"
        role="combobox"
        aria-expanded="true"
        aria-controls="{id}-results"
        aria-autocomplete="list"
        aria-activedescendant={found.ships.length ? optionId(current) : undefined}
        autocomplete="off"
        spellcheck="false"
      />
    </div>
    <div class="segmented" role="group" aria-label="Class">
      <button type="button" aria-pressed={cls === null} onclick={() => choose(null)}>All</button>
      {#each CLASSES as entry (entry.id)}
        <button
          type="button"
          aria-pressed={cls === entry.id}
          aria-label="{entry.short} {entry.name.toLowerCase()}"
          title={entry.name}
          onclick={() => choose(entry.id)}>{entry.short}</button
        >
      {/each}
    </div>
    <ul
      bind:this={list}
      id="{id}-results"
      class="ship-results"
      role="listbox"
      aria-label="Ships"
      tabindex="-1"
      {onkeydown}
      onpointerdown={(event) => event.preventDefault()}
      onclick={(event) => pick(found.ships[shipIndexAt(event.target)])}
      onpointermove={(event) => {
        const index = shipIndexAt(event.target);
        if (index >= 0) active = index;
      }}
    >
      {#each found.ships as ship, index (ship.id)}
        {#if found.recentCount > 0 && index === 0}
          <li class="ship-group" role="presentation">Recent</li>
        {/if}
        {#if found.recentCount > 0 && index === found.recentCount}
          <li class="ship-group" role="presentation">{query.trim() ? "Matches" : "Tier X and above"}</li>
        {/if}
        <li
          id={optionId(index)}
          class="ship-option"
          class:active={index === current}
          role="option"
          aria-selected={index === current}
          data-ship={ship.id}
        >
          <span class="ship-glyph"><ClassGlyph cls={ship.cls} side={request.side} size={18} /></span>
          <span class="ship-tier num">{roman(ship.tier)}</span>
          <span class="ship-name">{ship.name}</span>
          <span class="ship-nation">{nationName(ship.nation)}</span>
        </li>
      {:else}
        <li class="ship-empty" role="presentation">
          {query.trim() ? `No ship called “${query.trim()}”.` : "No ships to show."}
        </li>
      {/each}
    </ul>
    <p class="picker-foot">Arrow keys choose, Enter sets. Tier X and above shows first.</p>
  </div>
{/if}

<style>
  .popover {
    position: fixed;
    z-index: 60;
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr) auto;
    gap: var(--space-2);
    width: 22rem;
    max-width: calc(100vw - var(--space-4));
    padding: var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
    box-shadow: var(--shadow-pop);
    visibility: hidden;
  }

  .popover.placed {
    visibility: visible;
    animation: rise var(--duration-base) var(--ease-out);
  }

  .search-field {
    display: flex;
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

  .segmented {
    display: inline-flex;
    justify-self: start;
    padding: 2px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
  }

  .segmented button {
    min-height: 24px;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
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

  .ship-results {
    max-height: 18rem;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
    outline: none;
  }

  .ship-option {
    display: grid;
    grid-template-columns: 20px 2rem 1fr auto;
    align-items: center;
    gap: var(--space-2);
    min-height: 30px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    cursor: pointer;
  }

  .ship-option.active {
    background: var(--surface-hover);
  }

  .ship-tier {
    color: var(--text-muted);
    font-size: var(--fs-xs);
    text-align: right;
  }

  .ship-name {
    overflow: hidden;
    font-size: var(--fs-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ship-nation {
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  .ship-group {
    padding: var(--space-2) var(--space-2) var(--space-1);
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  .ship-empty {
    padding: var(--space-3) var(--space-2);
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .picker-foot {
    margin: 0 var(--space-1) var(--space-1);
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  @keyframes rise {
    from {
      opacity: 0;
      translate: 0 4px;
    }
  }
</style>
