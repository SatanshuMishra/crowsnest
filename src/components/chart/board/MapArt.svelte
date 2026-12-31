<svelte:options namespace="svg" />

<script lang="ts">
  interface Props {
    images: string[];
    size: number;
    muted: boolean;
  }

  let { images, size, muted }: Props = $props();
</script>

<g class={["map-art", { muted }]} data-layer="map" pointer-events="none">
  {#each images as href, index (index)}
    <image {href} x="0" y="0" width={size} height={size} preserveAspectRatio="none" />
  {/each}
</g>

<style>
  .muted {
    filter: var(--board-map-muted);
  }
</style>
