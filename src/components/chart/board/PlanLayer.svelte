<svelte:options namespace="svg" />

<script lang="ts">
  import type { CatalogIndex } from "../../../lib/chart/catalog.svelte";
  import {
    isShip,
    ofKind,
    placeShipLabels,
    routeCaption,
    routeStats,
    shipCaption,
    type ShipPose,
  } from "../../../lib/chart/render";
  import type { ChartLayers } from "../../../lib/chart/store.svelte";
  import type { PlanElement, ShipElement } from "../../../lib/chart/types";
  import PlanArea from "./PlanArea.svelte";
  import PlanArrow from "./PlanArrow.svelte";
  import PlanCircle from "./PlanCircle.svelte";
  import PlanMarker from "./PlanMarker.svelte";
  import PlanRings from "./PlanRings.svelte";
  import PlanRoute from "./PlanRoute.svelte";
  import PlanShip from "./PlanShip.svelte";
  import PlanText from "./PlanText.svelte";

  interface Props {
    elements: PlanElement[];
    index: CatalogIndex;
    layers: ChartLayers;
    selected: ReadonlySet<string>;
    k: number;
    hoverId?: string | null;
    poses?: ReadonlyMap<string, ShipPose> | null;
    exporting?: boolean;
  }

  let { elements, index, layers, selected, k, hoverId = null, poses = null, exporting = false }: Props = $props();

  const visible = $derived(elements.filter((element) => !isShip(element) || layers.enemies || element.side !== "enemy"));
  const ships = $derived(visible.filter(isShip));
  const everyShip = $derived(elements.filter(isShip));
  const areas = $derived(ofKind(visible, "area"));
  const circles = $derived(ofKind(visible, "circle"));
  const routes = $derived(ofKind(visible, "route"));
  const arrows = $derived(ofKind(visible, "arrow"));
  const markers = $derived(ofKind(visible, "marker"));
  const texts = $derived(ofKind(visible, "text"));
  const captionOf = $derived((ship: ShipElement): string => (layers.labels ? shipCaption(ship, index) : ""));
  const spots = $derived(
    layers.labels ? placeShipLabels({ ships, k, captionOf, poses, selected, obstacles: [...texts, ...markers] }) : null,
  );

  function posed(ship: ShipElement): ShipElement {
    const pose = poses?.get(ship.id);
    return pose ? { ...ship, ...pose } : ship;
  }
</script>

<g class="plan">
  {#each areas as element (element.id)}
    <PlanArea {element} hover={hoverId === element.id} />
  {/each}
  {#each circles as element (element.id)}
    <PlanCircle {element} {k} labelled={selected.has(element.id) || element.showRadius} hover={hoverId === element.id} />
  {/each}
  {#if layers.ranges}
    {#each ships as ship (ship.id)}
      <PlanRings ship={posed(ship)} {index} {k} labelled={layers.labels && (selected.has(ship.id) || exporting)} />
    {/each}
  {/if}
  {#each routes as element (element.id)}
    <PlanRoute
      {element}
      {k}
      caption={layers.labels ? routeCaption(routeStats(element, everyShip, index)) : null}
      hover={hoverId === element.id}
    />
  {/each}
  {#each arrows as element (element.id)}
    <PlanArrow {element} {k} hover={hoverId === element.id} />
  {/each}
  {#each ships as ship (ship.id)}
    <PlanShip
      {ship}
      pose={poses?.get(ship.id) ?? null}
      {k}
      caption={captionOf(ship)}
      spot={spots?.get(ship.id) ?? null}
      hover={hoverId === ship.id}
    />
  {/each}
  {#each markers as element (element.id)}
    <PlanMarker {element} {k} hover={hoverId === element.id} />
  {/each}
  {#each texts as element (element.id)}
    <PlanText {element} {k} hover={hoverId === element.id} />
  {/each}
</g>
