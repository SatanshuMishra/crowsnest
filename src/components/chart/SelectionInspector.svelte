<script lang="ts">
  import {
    copySelection,
    deleteSelection,
    duplicateSelection,
    flipSelection,
    patchShips,
    rotateSelection,
    toggleRing,
  } from "../../lib/chart/actions";
  import { RANGE_KINDS } from "../../lib/chart/catalog.svelte";
  import { TURN_STEP } from "../../lib/chart/keys";
  import { selectionSummary } from "../../lib/chart/panels";
  import { shipSizeOf } from "../../lib/chart/render";
  import { chart } from "../../lib/chart/store.svelte";
  import type { PlanElement, ShipElement, ShipState, Side } from "../../lib/chart/types";
  import Button from "../ui/Button.svelte";
  import ChartIcon from "./ChartIcon.svelte";
  import ChartIconButton from "./ChartIconButton.svelte";
  import ChartSwitch from "./ChartSwitch.svelte";
  import ChoiceGroup, { type ChoiceOption } from "./ChoiceGroup.svelte";
  import InspectorField from "./InspectorField.svelte";
  import ShipSizeField from "./ShipSizeField.svelte";

  interface Props {
    list: readonly PlanElement[];
  }

  let { list }: Props = $props();

  const SIDES: readonly ChoiceOption<Side>[] = [
    { value: "ally", label: "Friendly" },
    { value: "enemy", label: "Enemy" },
  ];
  const STATES: readonly ChoiceOption<ShipState>[] = [
    { value: "active", label: "Active" },
    { value: "unspotted", label: "Unspotted" },
  ];

  const catalog = chart.catalog;
  const isShip = (element: PlanElement): element is ShipElement => element.kind === "ship";
  const ships = $derived(list.filter(isShip));
  const ids = $derived(ships.map((ship) => ship.id));
  const hasRange = (ship: ShipElement, kind: (typeof RANGE_KINDS)[number]): boolean =>
    catalog.rangeValue({ ...ship, build: "stock" }, kind.id) !== null;
  const ranges = $derived(
    RANGE_KINDS.flatMap((kind) => {
      const holders = ships.filter((ship) => hasRange(ship, kind));
      return holders.length ? [{ kind, holders, on: holders.every((ship) => ship.rings.includes(kind.id)) }] : [];
    }),
  );

  function shared<T>(read: (ship: ShipElement) => T): T | null {
    const first = ships[0];
    return first && ships.every((ship) => read(ship) === read(first)) ? read(first) : null;
  }
</script>

<header class="inspector-head">
  <span class="kind-icon"><ChartIcon name="select" size={20} /></span>
  <div>
    <h2 class="inspector-title" tabindex="-1" data-inspector-title>{list.length} selected</h2>
    <p class="inspector-meta">{selectionSummary(list)}</p>
  </div>
</header>

{#if ships.length}
  <section class="inspector-section">
    <h3 class="section-label">Ships</h3>
    <InspectorField label="Status">
      {#snippet children()}
        <ChoiceGroup label="Status" options={STATES} value={shared((ship) => ship.state)} onchange={(state) => patchShips(ids, { state })} />
      {/snippet}
    </InspectorField>
    <InspectorField label="Side">
      {#snippet children()}
        <ChoiceGroup label="Side" options={SIDES} value={shared((ship) => ship.side)} onchange={(side) => patchShips(ids, { side })} />
      {/snippet}
    </InspectorField>
    <ShipSizeField value={shared(shipSizeOf)} onchange={(size) => patchShips(ids, { size })} />
    <InspectorField label="Turn group">
      {#snippet children(field)}
        <div class="turn-row" role="group" aria-labelledby={field.label}>
          <ChartIconButton small icon="undo" label="Turn left 15°" hint="[" onclick={() => rotateSelection(-TURN_STEP)} />
          <ChartIconButton small icon="redo" label="Turn right 15°" hint="]" onclick={() => rotateSelection(TURN_STEP)} />
        </div>
      {/snippet}
    </InspectorField>
    <InspectorField label="Flip across the map" note="Moves the selection to the other half of the map.">
      {#snippet children(field)}
        <div class="actions-row" role="group" aria-labelledby={field.label} aria-describedby={field.described}>
          <Button size="sm" onclick={() => flipSelection("topBottom")}>Flip vertically</Button>
          <Button size="sm" onclick={() => flipSelection("leftRight")}>Flip horizontally</Button>
        </div>
      {/snippet}
    </InspectorField>
    {#if ranges.length}
      <ul class="range-list">
        {#each ranges as range (range.kind.id)}
          <li class="range-row">
            <ChartSwitch
              label={range.kind.label}
              checked={range.on}
              onchange={() => toggleRing(range.holders.map((ship) => ship.id), range.kind.id)}
            />
            <span class="range-value num">{range.holders.length} of {ships.length}</span>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<section class="inspector-section">
  <div class="actions-row">
    <Button size="sm" onclick={() => duplicateSelection()}><ChartIcon name="copy" size={16} />Duplicate</Button>
    <Button size="sm" onclick={() => copySelection()}><ChartIcon name="page" size={16} />Copy</Button>
    <Button size="sm" variant="danger" onclick={() => deleteSelection()}><ChartIcon name="trash" size={16} />Delete</Button>
  </div>
</section>
