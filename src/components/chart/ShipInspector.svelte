<script lang="ts">
  import { assignShip, normalHeading, patchShips, toggleRing } from "../../lib/chart/actions";
  import { torpedoChoice } from "../../lib/chart/catalog.svelte";
  import { belowOf } from "../../lib/chart/chrome.svelte";
  import { formatKm } from "../../lib/chart/geometry";
  import { CLASSES } from "../../lib/chart/hulls";
  import { overlays } from "../../lib/chart/overlays.svelte";
  import { headingFrom, shipHeading } from "../../lib/chart/panels";
  import { shipSizeOf } from "../../lib/chart/render";
  import { chart } from "../../lib/chart/store.svelte";
  import type { ShipBuild, ShipClass, ShipElement, ShipState, Side } from "../../lib/chart/types";
  import ChartIcon from "./ChartIcon.svelte";
  import ChartIconButton from "./ChartIconButton.svelte";
  import ChartSwitch from "./ChartSwitch.svelte";
  import ChoiceGroup, { type ChoiceOption } from "./ChoiceGroup.svelte";
  import ClassGlyph from "./ClassGlyph.svelte";
  import InspectorField from "./InspectorField.svelte";
  import ShipSizeField from "./ShipSizeField.svelte";

  interface Props {
    ship: ShipElement;
  }

  let { ship }: Props = $props();

  const LABEL_LIMIT = 28;
  const TURN_DEGREES = 15;
  const SIDES: readonly ChoiceOption<Side>[] = [
    { value: "ally", label: "Friendly" },
    { value: "enemy", label: "Enemy" },
  ];
  const CLASS_CHOICES: readonly ChoiceOption<ShipClass>[] = CLASSES.map((entry) => ({
    value: entry.id,
    label: entry.name,
    text: entry.short,
  }));
  const STATES: readonly ChoiceOption<ShipState>[] = [
    { value: "active", label: "Active" },
    { value: "unspotted", label: "Unspotted" },
  ];
  const BUILDS: readonly ChoiceOption<ShipBuild>[] = [
    { value: "concealed", label: "Concealment" },
    { value: "stock", label: "Stock" },
  ];

  const catalog = chart.catalog;
  const hull = $derived(catalog.shipById(ship.shipId));
  const heading = $derived(shipHeading(ship, hull));
  const stats = $derived(catalog.statsFor(ship));
  const ranges = $derived(catalog.availableRanges(ship));
  const detection = $derived(catalog.rangeValue(ship, "detect") ?? stats.conceal);

  function chooseShip(event: MouseEvent & { currentTarget: EventTarget & HTMLButtonElement }) {
    overlays.openShipPicker({
      at: belowOf(event.currentTarget),
      side: ship.side,
      cls: ship.cls,
      onPick: (shipId) => assignShip(ship.id, shipId),
    });
  }

  function setLabel(event: Event & { currentTarget: EventTarget & HTMLInputElement }) {
    const label = event.currentTarget.value.trim();
    if (label !== ship.label) patchShips([ship.id], { label });
  }

  function chooseTorpedo(event: Event & { currentTarget: EventTarget & HTMLSelectElement }) {
    patchShips([ship.id], { torpIndex: Number(event.currentTarget.value) });
  }

  function setHeading(event: Event & { currentTarget: EventTarget & HTMLInputElement }) {
    const next = headingFrom(event.currentTarget.value, ship.heading);
    event.currentTarget.value = String(Math.round(next));
    if (next !== ship.heading) patchShips([ship.id], { heading: next });
  }

  function turn(delta: number) {
    patchShips([ship.id], { heading: normalHeading(ship.heading + delta) });
  }
</script>

<header class="inspector-head">
  <ClassGlyph cls={ship.cls} side={ship.side} state={ship.state} size={28} />
  <div>
    <h2 class="inspector-title" tabindex="-1" data-inspector-title>{heading.title}</h2>
    <p class="inspector-meta">{heading.meta}</p>
  </div>
</header>

<section class="inspector-section">
  <InspectorField label="Ship">
    {#snippet children(ids)}
      <button type="button" class="field-button" aria-labelledby={ids.label} aria-haspopup="dialog" onclick={chooseShip}>
        <ChartIcon name="search" size={16} />
        <span>{hull ? hull.name : "Choose a ship"}</span>
        <ChartIcon name="chevronDown" size={14} />
      </button>
    {/snippet}
  </InspectorField>
  <InspectorField label="Label">
    {#snippet children(ids)}
      <input
        type="text"
        class="text-input"
        aria-labelledby={ids.label}
        value={ship.label}
        placeholder="Player, division or role"
        maxlength={LABEL_LIMIT}
        spellcheck="false"
        onchange={setLabel}
      />
    {/snippet}
  </InspectorField>
  <InspectorField label="Side">
    {#snippet children()}
      <ChoiceGroup label="Side" options={SIDES} value={ship.side} onchange={(side) => patchShips([ship.id], { side })} />
    {/snippet}
  </InspectorField>
  <InspectorField label="Class" note={ship.shipId ? "Changing the class clears the chosen ship." : undefined}>
    {#snippet children()}
      <ChoiceGroup
        label="Class"
        options={CLASS_CHOICES}
        value={ship.cls}
        onchange={(cls) => patchShips([ship.id], { cls, shipId: null })}
      />
    {/snippet}
  </InspectorField>
  <InspectorField label="Status">
    {#snippet children()}
      <ChoiceGroup label="Status" options={STATES} value={ship.state} onchange={(state) => patchShips([ship.id], { state })} />
    {/snippet}
  </InspectorField>
  <InspectorField label="Heading">
    {#snippet children()}
      <div class="heading-row">
        <input
          type="number"
          class="text-input num"
          min="0"
          max="359"
          step="5"
          aria-label="Heading in degrees"
          value={Math.round(ship.heading)}
          onchange={setHeading}
        />
        <span class="unit" aria-hidden="true">°</span>
        <ChartIconButton small icon="undo" label="Turn left 15°" hint="[" onclick={() => turn(-TURN_DEGREES)} />
        <ChartIconButton small icon="redo" label="Turn right 15°" hint="]" onclick={() => turn(TURN_DEGREES)} />
      </div>
    {/snippet}
  </InspectorField>
  <ShipSizeField value={shipSizeOf(ship)} onchange={(size) => patchShips([ship.id], { size })} />
</section>

<section class="inspector-section">
  <h3 class="section-label">Ranges</h3>
  {#if ranges.length}
    <ul class="range-list">
      {#each ranges as kind (kind.id)}
        {const value = $derived(catalog.rangeValue(ship, kind.id))}
        <li class="range-row">
          <ChartSwitch label={kind.label} checked={ship.rings.includes(kind.id)} onchange={() => toggleRing([ship.id], kind.id)} />
          {#if kind.id === "torp" && stats.torp.length > 1}
            <select class="text-input mini num" aria-label="Torpedo" value={torpedoChoice(stats.torp, ship.torpIndex)} onchange={chooseTorpedo}>
              {#each stats.torp as km, choice (choice)}
                <option value={choice}>{formatKm(km)}</option>
              {/each}
            </select>
          {:else}
            <span class="range-value num">{value === null ? "—" : formatKm(value)}</span>
          {/if}
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted-line">No ranges for this ship.</p>
  {/if}
  <InspectorField label="Build" note="Concealment assumes the module, the captain skill and camouflage, about 21% less.">
    {#snippet children()}
      <ChoiceGroup label="Build" options={BUILDS} value={ship.build} onchange={(build) => patchShips([ship.id], { build })} />
    {/snippet}
  </InspectorField>
</section>

<section class="inspector-section">
  <h3 class="section-label">At a glance</h3>
  <dl class="facts num">
    <div><dt>Speed</dt><dd>{catalog.speedOf(ship)} kn</dd></div>
    <div><dt>Detected at</dt><dd>{formatKm(detection)}</dd></div>
    {#if stats.main}
      <div><dt>Main battery</dt><dd>{formatKm(stats.main)}</dd></div>
    {/if}
    {#if stats.radar}
      <div><dt>Radar</dt><dd>{formatKm(stats.radar)}</dd></div>
    {/if}
    {#if stats.hydro}
      <div>
        <dt>Hydro</dt>
        <dd>{formatKm(stats.hydro)}{stats.hydroTorp ? `, torpedoes ${formatKm(stats.hydroTorp)}` : ""}</dd>
      </div>
    {/if}
  </dl>
</section>
