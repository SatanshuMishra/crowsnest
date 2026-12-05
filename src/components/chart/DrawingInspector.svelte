<script lang="ts">
  import { deleteSelection, duplicateSelection, setStyle, type Drawing } from "../../lib/chart/actions";
  import { DEFAULT_KNOTS } from "../../lib/chart/geometry";
  import {
    className,
    DASHES,
    drawingHeading,
    ELEMENT_COLORS,
    LINE_WIDTHS,
    MARKERS,
    radiusFrom,
    shipCaption,
    SIDE_NAMES,
    TEXT_SIZES,
  } from "../../lib/chart/panels";
  import { chart } from "../../lib/chart/store.svelte";
  import type { HeadKey, PlanElement, ShipElement } from "../../lib/chart/types";
  import Button from "../ui/Button.svelte";
  import ChartIcon from "./ChartIcon.svelte";
  import ChoiceGroup, { type ChoiceOption } from "./ChoiceGroup.svelte";
  import InspectorField from "./InspectorField.svelte";
  import Swatches from "./Swatches.svelte";

  interface Props {
    element: Drawing;
  }

  let { element }: Props = $props();

  const TEXT_LIMIT = 120;
  const SIZE_CHOICES = TEXT_SIZES.map((size) => ({ value: size.value, label: size.label }));
  const MARKER_CHOICES = MARKERS.map((marker) => ({ ...marker, icon: marker.value }));
  const WIDTH_CHOICES = LINE_WIDTHS.map((width) => ({ value: width.value, label: width.label }));
  const DASH_CHOICES = DASHES.map((dash) => ({ value: dash.value, label: dash.label }));
  const HEAD_CHOICES: readonly ChoiceOption<HeadKey>[] = [
    { value: "none", label: "None" },
    { value: "end", label: "End" },
    { value: "both", label: "Both" },
  ];

  const catalog = chart.catalog;
  const isShip = (entry: PlanElement): entry is ShipElement => entry.kind === "ship";
  const ships = $derived(chart.elements.filter(isShip));
  const heading = $derived(drawingHeading(element, ships, (ship) => catalog.speedOf(ship)));
  const width = $derived("width" in element ? element.width : null);
  const dash = $derived("dash" in element ? element.dash : null);
  const head = $derived(element.kind === "arrow" || element.kind === "route" ? element.head : null);

  function edit(update: (entry: Drawing) => Drawing) {
    chart.updateElements([element.id], (entry) => (entry.kind === "ship" ? entry : update(entry)));
  }

  function setText(event: Event & { currentTarget: EventTarget & HTMLTextAreaElement }) {
    const text = event.currentTarget.value;
    if (!text.trim()) {
      event.currentTarget.value = element.kind === "text" ? element.text : "";
      return;
    }
    edit((entry) => (entry.kind === "text" ? { ...entry, text } : entry));
  }

  function setRadius(event: Event & { currentTarget: EventTarget & HTMLInputElement }) {
    if (element.kind !== "circle") return;
    const r = radiusFrom(event.currentTarget.value, element.r);
    event.currentTarget.value = r.toFixed(2);
    if (r !== element.r) edit((entry) => (entry.kind === "circle" ? { ...entry, r } : entry));
  }

  function setTimedFor(event: Event & { currentTarget: EventTarget & HTMLSelectElement }) {
    const shipId = event.currentTarget.value || null;
    edit((entry) => (entry.kind === "route" ? { ...entry, shipId } : entry));
  }

  function shipOption(ship: ShipElement): string {
    const name = shipCaption(ship, catalog.shipById(ship.shipId)) || `${SIDE_NAMES[ship.side]} ${className(ship.cls).toLowerCase()}`;
    return `${name} · ${catalog.speedOf(ship)} kn`;
  }
</script>

<header class="inspector-head">
  <span class="kind-icon"><ChartIcon name={heading.icon} size={20} /></span>
  <div>
    <h2 class="inspector-title" tabindex="-1" data-inspector-title>{heading.title}</h2>
    {#if heading.meta}
      <p class="inspector-meta num">{heading.meta}</p>
    {/if}
  </div>
</header>

<section class="inspector-section">
  {#if element.kind === "text"}
    <InspectorField label="Text">
      {#snippet children(ids)}
        <textarea class="text-input" rows="2" aria-labelledby={ids.label} maxlength={TEXT_LIMIT} value={element.text} onchange={setText}
        ></textarea>
      {/snippet}
    </InspectorField>
    <InspectorField label="Size">
      {#snippet children()}
        <ChoiceGroup
          label="Size"
          options={SIZE_CHOICES}
          value={element.size}
          onchange={(size) => edit((entry) => (entry.kind === "text" ? { ...entry, size } : entry))}
        />
      {/snippet}
    </InspectorField>
  {/if}
  {#if element.kind === "marker"}
    <InspectorField label="Marker">
      {#snippet children()}
        <ChoiceGroup
          label="Marker"
          options={MARKER_CHOICES}
          value={element.icon}
          onchange={(icon) => edit((entry) => (entry.kind === "marker" ? { ...entry, icon } : entry))}
        />
      {/snippet}
    </InspectorField>
  {/if}
  <InspectorField label="Colour">
    {#snippet children()}
      <Swatches keys={ELEMENT_COLORS} value={element.color} onchange={(color) => setStyle({ color })} />
    {/snippet}
  </InspectorField>
  {#if width !== null}
    <InspectorField label="Width">
      {#snippet children()}
        <ChoiceGroup label="Width" options={WIDTH_CHOICES} value={width} onchange={(next) => setStyle({ width: next })} />
      {/snippet}
    </InspectorField>
  {/if}
  {#if dash !== null}
    <InspectorField label="Line">
      {#snippet children()}
        <ChoiceGroup label="Line" options={DASH_CHOICES} value={dash} onchange={(next) => setStyle({ dash: next })} />
      {/snippet}
    </InspectorField>
  {/if}
  {#if head !== null}
    <InspectorField label="Ends">
      {#snippet children()}
        <ChoiceGroup label="Ends" options={HEAD_CHOICES} value={head} onchange={(next) => setStyle({ head: next })} />
      {/snippet}
    </InspectorField>
  {/if}
  {#if element.kind === "circle"}
    <InspectorField label="Radius">
      {#snippet children()}
        <div class="heading-row">
          <input
            type="number"
            class="text-input num"
            min="0.1"
            step="0.1"
            aria-label="Radius in kilometres"
            value={element.r.toFixed(2)}
            onchange={setRadius}
          />
          <span class="unit" aria-hidden="true">km</span>
        </div>
      {/snippet}
    </InspectorField>
  {/if}
  {#if element.kind === "route"}
    <InspectorField label="Timed for" note="Travel time uses the map speed of the ship, about five times its listed knots.">
      {#snippet children(ids)}
        <select class="text-input" aria-labelledby={ids.label} aria-describedby={ids.described} value={element.shipId ?? ""} onchange={setTimedFor}>
          <option value="">No ship, {element.knots ?? DEFAULT_KNOTS} kn</option>
          {#each ships as ship (ship.id)}
            <option value={ship.id}>{shipOption(ship)}</option>
          {/each}
        </select>
      {/snippet}
    </InspectorField>
  {/if}
  {#if element.kind === "arrow" && element.control}
    <div class="actions-row">
      <Button size="sm" onclick={() => edit((entry) => (entry.kind === "arrow" ? { ...entry, control: null } : entry))}>
        <ChartIcon name="line" size={16} />Straighten
      </Button>
    </div>
  {/if}
</section>

<section class="inspector-section">
  <div class="actions-row">
    <Button size="sm" onclick={() => duplicateSelection()}><ChartIcon name="copy" size={16} />Duplicate</Button>
    <Button size="sm" variant="danger" onclick={() => deleteSelection()}><ChartIcon name="trash" size={16} />Delete</Button>
  </div>
</section>
