<script lang="ts">
  import type { ShipClass, Side } from "../../lib/chart/types";
  import HullMark from "./HullMark.svelte";

  interface Props {
    cls: ShipClass;
    side?: Side;
    size?: number;
    state?: "active" | "unspotted";
  }

  let { cls, side = "ally", size = 20, state = "active" }: Props = $props();
</script>

<svg class="class-glyph" width={size} height={size} viewBox="-12 -12 24 24" aria-hidden="true" focusable="false">
  <HullMark {cls} {side} size={24} {state} />
</svg>

<style>
  .class-glyph {
    flex: none;
    display: block;
  }
</style>
