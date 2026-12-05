<svelte:options namespace="svg" />

<script lang="ts">
  import type { LabelAnchor } from "../../../lib/chart/render";
  import type { Point } from "../../../lib/chart/types";
  import LabelText from "./LabelText.svelte";
  import Pinned from "./Pinned.svelte";

  interface Props {
    at: Point;
    k: number;
    text: string;
    size: number;
    dy?: number;
    anchor?: LabelAnchor;
    tone?: string | null;
    measure?: boolean;
  }

  let { at, k, text, size, dy = 0, anchor = "middle", tone = null, measure = false }: Props = $props();
</script>

<Pinned {at} {k}>
  <LabelText {text} {size} y={dy} {anchor} {tone} {measure} />
</Pinned>
