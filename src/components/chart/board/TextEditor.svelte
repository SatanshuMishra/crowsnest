<script lang="ts">
  import { FONT_PX } from "../../../lib/chart/render";
  import type { TextSize } from "../../../lib/chart/types";

  interface Props {
    text: string;
    size: TextSize;
    tone: string;
    left: number;
    top: number;
    onfinish: (text: string, commit: boolean) => void;
  }

  let { text, size, tone, left, top, onfinish }: Props = $props();

  let done = false;

  function finish(input: HTMLInputElement, commit: boolean): void {
    if (done) return;
    done = true;
    onfinish(input.value, commit);
  }

  function focusOnMount(input: HTMLInputElement): void {
    input.focus();
    input.select();
  }

  function onKeyDown(event: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    event.stopPropagation();
    if (event.key === "Enter") finish(event.currentTarget, true);
    if (event.key === "Escape") finish(event.currentTarget, false);
  }
</script>

<input
  class="text-editor"
  class:large={size === "lg"}
  style:left="{left}px"
  style:font-size="{FONT_PX[size]}px"
  style:top="{top}px"
  style:--note={tone}
  value={text}
  placeholder="Type a note"
  aria-label="Note text"
  spellcheck="false"
  onkeydown={onKeyDown}
  onblur={(event) => finish(event.currentTarget, true)}
  {@attach focusOnMount}
/>

<style>
  .text-editor {
    position: absolute;
    z-index: 8;
    min-width: 12rem;
    height: var(--target-min);
    padding: 0 var(--space-2);
    border: 1.5px solid var(--note, var(--plan-ink));
    border-radius: var(--radius-sm);
    background: var(--plan-halo);
    color: var(--plan-ink);
    font-family: var(--font-ui);
    font-weight: var(--weight-strong);
    translate: 0 -50%;
    outline: none;
    box-shadow: var(--shadow-pop);
  }

  .text-editor:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }

  .large {
    height: calc(var(--target-min) + var(--space-2) * 0.75);
  }
</style>
