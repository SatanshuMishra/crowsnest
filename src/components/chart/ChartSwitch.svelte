<script lang="ts">
  interface Props {
    checked: boolean;
    label: string;
    onchange: (checked: boolean) => void;
    small?: boolean;
  }

  let { checked, label, onchange, small = false }: Props = $props();
</script>

<button type="button" role="switch" class={["switch-row", { small }]} aria-checked={checked} onclick={() => onchange(!checked)}>
  <span class="track" aria-hidden="true"></span>
  <span class="text">{label}</span>
</button>

<style>
  .switch-row {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    min-height: 28px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text);
    font-size: var(--fs-sm);
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
  }

  .small {
    font-size: var(--fs-xs);
  }

  .text {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .track {
    position: relative;
    flex: none;
    width: 28px;
    height: 16px;
    border: 1px solid var(--border-strong);
    border-radius: 8px;
    transition: background var(--duration-fast) var(--ease-out);
  }

  .track::after {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--text-muted);
    content: "";
    transition:
      translate var(--duration-fast) var(--ease-out),
      background var(--duration-fast) var(--ease-out);
  }

  .switch-row[aria-checked="true"] .track {
    border-color: var(--accent);
    background: var(--accent);
  }

  .switch-row[aria-checked="true"] .track::after {
    translate: 12px 0;
    background: var(--accent-contrast);
  }
</style>
