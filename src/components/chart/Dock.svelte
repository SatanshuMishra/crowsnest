<script lang="ts">
  import { setDraft, setTool } from "../../lib/chart/actions";
  import { focusStep } from "../../lib/chart/roving";
  import { className, DRAW_TOOL_INFO, SIDE_NAMES } from "../../lib/chart/panels";
  import { chart, isDrawTool } from "../../lib/chart/store.svelte";
  import ToolButton from "./ToolButton.svelte";

  const tool = $derived(chart.ui.tool);
  const draft = $derived(chart.ui.draft);
  const draw = $derived(DRAW_TOOL_INFO[isDrawTool(tool) ? tool : chart.ui.lastDraw]);
  const shipLabel = $derived(
    `Ship, ${SIDE_NAMES[draft.side].toLowerCase()} ${className(draft.cls).toLowerCase()}`,
  );

  function armShip() {
    setDraft({ oneShot: false });
    setTool("ship");
  }

  function onkeydown(event: KeyboardEvent & { currentTarget: EventTarget & HTMLDivElement }) {
    focusStep(event, Array.from(event.currentTarget.querySelectorAll("button")), "vertical");
  }
</script>

<div class="tool-dock" role="toolbar" aria-label="Tools" aria-orientation="vertical" tabindex="-1" {onkeydown}>
  <ToolButton label="Select" hint="V" icon="select" active={tool === "select"} onclick={() => setTool("select")} />
  <ToolButton label="Pan" hint="H" icon="hand" active={tool === "pan"} onclick={() => setTool("pan")} />
  <span class="sep" aria-hidden="true"></span>
  <ToolButton label={shipLabel} hint="S" glyph={draft} active={tool === "ship"} onclick={armShip} />
  <ToolButton
    label="Draw, {draw.label.toLowerCase()}"
    hint={draw.key}
    icon={draw.icon}
    corner
    active={isDrawTool(tool)}
    onclick={() => setTool(draw.id)}
  />
  <ToolButton label="Ruler" hint="M" icon="ruler" active={tool === "ruler"} onclick={() => setTool("ruler")} />
  <span class="sep" aria-hidden="true"></span>
  <ToolButton label="Laser pointer" hint="K" icon="laser" active={tool === "laser"} onclick={() => setTool("laser")} />
  <ToolButton label="Ink pen" hint="D" icon="ink" active={tool === "ink"} onclick={() => setTool("ink")} />
  <ToolButton label="Eraser" hint="E" icon="eraser" active={tool === "eraser"} onclick={() => setTool("eraser")} />
</div>

<style>
  .tool-dock {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: max-content;
    padding: 4px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--glass);
    box-shadow: var(--shadow-pop);
    backdrop-filter: blur(14px) saturate(1.2);
  }

  .sep {
    height: 1px;
    margin: 2px 6px;
    background: var(--border-strong);
  }
</style>
