<script lang="ts">
  import { tick } from "svelte";
  import { updatePage } from "../../lib/chart/actions";
  import { className, fleetMeta, isClock, pageSummary, shipCaption } from "../../lib/chart/panels";
  import { chart } from "../../lib/chart/store.svelte";
  import type { Page, Plan, PlanElement, ShipElement, Side } from "../../lib/chart/types";
  import ClassGlyph from "./ClassGlyph.svelte";
  import InspectorField from "./InspectorField.svelte";

  interface Props {
    page: Page;
    plan: Plan;
  }

  let { page, plan }: Props = $props();

  const NAME_LIMIT = 40;
  const NOTES_LIMIT = 400;
  const CLOCK_LIMIT = 5;
  const CLOCK_ERROR = "Write the clock as minutes and seconds, like 18:30.";
  const FLEETS: readonly { side: Side; label: string }[] = [
    { side: "ally", label: "Friendly" },
    { side: "enemy", label: "Enemy" },
  ];

  const catalog = chart.catalog;
  const index = $derived(plan.pageIds.indexOf(page.id));
  const isShip = (element: PlanElement): element is ShipElement => element.kind === "ship";
  const ships = $derived(page.elements.filter(isShip));
  let clockError = $state<string | null>(null);

  function setName(event: Event & { currentTarget: EventTarget & HTMLInputElement }) {
    const name = event.currentTarget.value.trim();
    if (!name) {
      event.currentTarget.value = page.name;
      return;
    }
    if (name !== page.name) updatePage(page.id, { name });
  }

  function setClock(event: Event & { currentTarget: EventTarget & HTMLInputElement }) {
    const clock = event.currentTarget.value.trim();
    if (!isClock(clock)) {
      clockError = CLOCK_ERROR;
      return;
    }
    clockError = null;
    if (clock !== page.clock) updatePage(page.id, { clock });
  }

  function setNotes(event: Event & { currentTarget: EventTarget & HTMLTextAreaElement }) {
    const notes = event.currentTarget.value.trim();
    if (notes !== (page.notes ?? "")) updatePage(page.id, { notes });
  }

  async function select(id: string) {
    chart.setUi({ selection: [id] });
    await tick();
    document.querySelector<HTMLElement>("[data-inspector-title]")?.focus();
  }
</script>

<header class="inspector-head">
  <span class="kind-icon num">{index + 1}</span>
  <div>
    <h2 class="inspector-title" tabindex="-1" data-inspector-title>{page.name}</h2>
    <p class="inspector-meta">{pageSummary(page, index, plan.pageIds.length)}</p>
  </div>
</header>

<section class="inspector-section">
  <InspectorField label="Page name">
    {#snippet children(ids)}
      <input type="text" class="text-input" aria-labelledby={ids.label} value={page.name} maxlength={NAME_LIMIT} onchange={setName} />
    {/snippet}
  </InspectorField>
  <InspectorField label="Battle clock" note="The time left on the battle clock for this phase." error={clockError}>
    {#snippet children(ids)}
      <input
        type="text"
        class="text-input num narrow"
        aria-label="Battle clock, minutes and seconds left"
        aria-describedby={ids.described}
        aria-invalid={clockError !== null}
        inputmode="numeric"
        maxlength={CLOCK_LIMIT}
        value={page.clock}
        onchange={setClock}
      />
    {/snippet}
  </InspectorField>
  <InspectorField label="Notes">
    {#snippet children(ids)}
      <textarea
        class="text-input"
        rows="3"
        aria-labelledby={ids.label}
        placeholder="Calls for this phase, shown when presenting"
        maxlength={NOTES_LIMIT}
        value={page.notes ?? ""}
        onchange={setNotes}
      ></textarea>
    {/snippet}
  </InspectorField>
</section>

{#each FLEETS as fleet (fleet.side)}
  {const list = $derived(ships.filter((ship) => ship.side === fleet.side))}
  <section class="inspector-section">
    <h3 class="section-label">{fleet.label}</h3>
    {#if list.length}
      <ul class="fleet-list">
        {#each list as ship (ship.id)}
          {const meta = $derived(fleetMeta(ship))}
          <li>
            <button type="button" class="fleet-row" onclick={() => select(ship.id)}>
              <ClassGlyph cls={ship.cls} side={ship.side} state={ship.state} size={16} />
              <span class="fleet-name">{shipCaption(ship, catalog.shipById(ship.shipId)) || className(ship.cls)}</span>
              {#if meta}<span class="fleet-meta">{meta}</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="muted-line">None on this page.</p>
    {/if}
  </section>
{/each}

<p class="inspector-tip">Right-click the map for everything you can add. Select something to edit it here.</p>
