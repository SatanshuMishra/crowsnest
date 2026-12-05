<svelte:options namespace="svg" />

<script lang="ts">
  import { inkPath } from "../../../lib/chart/render";
  import type { InkStroke } from "../../../lib/chart/types";
  import InkPath from "./InkPath.svelte";

  interface Props {
    stroke: InkStroke;
  }

  let { stroke }: Props = $props();

  const d = $derived(inkPath(stroke.points));
</script>

<InkPath {d} color={stroke.color} width={stroke.width} />
