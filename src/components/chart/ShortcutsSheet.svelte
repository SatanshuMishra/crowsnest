<script lang="ts" module>
  export interface ShortcutGroup {
    title: string;
    rows: readonly (readonly [string, string])[];
  }

  export const SHORTCUTS: readonly ShortcutGroup[] = [
    {
      title: "Tools",
      rows: [
        ["V", "Select"],
        ["H or hold Space", "Pan"],
        ["S", "Ship"],
        ["A", "Arrow"],
        ["C", "Curved arrow"],
        ["R", "Route"],
        ["L", "Line"],
        ["O", "Circle"],
        ["Z", "Area"],
        ["T", "Text"],
        ["P", "Marker"],
        ["M", "Ruler"],
      ],
    },
    {
      title: "Discussion",
      rows: [
        ["K", "Laser pointer"],
        ["D", "Ink pen"],
        ["E", "Eraser"],
        ["I", "Show or hide ink"],
        ["F", "Present"],
      ],
    },
    {
      title: "Ships",
      rows: [
        ["1 to 5", "Class while placing"],
        ["X", "Swap side while placing"],
        ["[ and ]", "Turn 15°"],
        ["Double-click", "Choose the ship"],
      ],
    },
    {
      title: "Edit",
      rows: [
        ["Ctrl+Z", "Undo"],
        ["Ctrl+Shift+Z", "Redo"],
        ["Ctrl+C, X, V", "Copy, cut, paste at the pointer"],
        ["Ctrl+D", "Duplicate"],
        ["Ctrl+A", "Select all"],
        ["Delete", "Delete"],
        ["Arrow keys", "Nudge, Shift for 1 km"],
        ["Alt+drag", "Duplicate while moving"],
      ],
    },
    {
      title: "View and pages",
      rows: [
        ["Right-click", "Board menu"],
        ["Shift+F10", "Board menu from the keyboard"],
        ["Scroll", "Zoom"],
        ["Shift+1", "Fit the map"],
        ["Page Up, Page Down", "Previous and next page"],
        ["G", "Grid"],
        ["Ctrl+Shift+C", "Copy the page as an image"],
        ["?", "This sheet"],
      ],
    },
  ];

  const JOINERS = [", ", " or ", " and ", " to "];

  export interface KeyPart {
    text: string;
    joiner: boolean;
  }

  export function keyParts(keys: string): KeyPart[] {
    const first = JOINERS.map((word) => ({ word, at: keys.indexOf(word) }))
      .filter((hit) => hit.at >= 0)
      .sort((a, b) => a.at - b.at)[0];
    if (!first) return keys ? [{ text: keys, joiner: false }] : [];
    return [
      { text: keys.slice(0, first.at), joiner: false },
      { text: first.word.trim(), joiner: true },
      ...keyParts(keys.slice(first.at + first.word.length)),
    ];
  }
</script>

<script lang="ts">
  import { overlays } from "../../lib/chart/overlays.svelte";
  import ChartDialog from "./ChartDialog.svelte";

  function close(): void {
    overlays.sheet = null;
  }
</script>

{#if overlays.sheet === "shortcuts"}
  <ChartDialog title="Keyboard shortcuts" width="52rem" onclose={close}>
    <div class="columns">
      {#each SHORTCUTS as group (group.title)}
        <section>
          <h3>{group.title}</h3>
          <dl>
            {#each group.rows as [keys, what] (keys)}
              <div>
                <dt>
                  {#each keyParts(keys) as part, index (index)}
                    {#if part.joiner}
                      <span class="joiner">{part.text}</span>
                    {:else}
                      <kbd>{part.text}</kbd>
                    {/if}
                  {/each}
                </dt>
                <dd>{what}</dd>
              </div>
            {/each}
          </dl>
        </section>
      {/each}
    </div>
  </ChartDialog>
{/if}

<style>
  .columns {
    columns: 2 22rem;
    column-gap: var(--space-6);
    padding: var(--space-4) var(--space-5) var(--space-5);
    overflow-y: auto;
  }

  section {
    break-inside: avoid;
    margin-bottom: var(--space-4);
  }

  h3 {
    margin: 0 0 var(--space-1);
    color: var(--text-muted);
    font-size: var(--fs-xs);
    font-weight: var(--weight-medium);
  }

  dl {
    margin: 0;
  }

  dl div {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-1) 0;
    border-bottom: 1px solid var(--border);
    font-size: var(--fs-sm);
  }

  dt {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1);
  }

  dd {
    margin: 0;
    color: var(--text-muted);
    text-align: right;
  }

  .joiner {
    color: var(--text-muted);
  }

  kbd {
    display: inline-block;
    min-width: 1.5em;
    padding: 0 0.35em;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    font-family: var(--font-ui);
    font-size: var(--fs-xs);
    line-height: 1.5;
    text-align: center;
  }
</style>
