<script lang="ts">
  interface Props {
    checked: boolean;
    locked: boolean;
    label?: string;
    describedBy?: string;
    onclick: (event: MouseEvent) => void;
  }

  let { checked, locked, label, describedBy, onclick }: Props = $props();
</script>

<input
  type="checkbox"
  {checked}
  aria-label={label}
  aria-describedby={describedBy}
  aria-disabled={locked || undefined}
  {onclick}
/>

<style>
  input {
    display: grid;
    flex: none;
    place-content: center;
    width: 18px;
    height: 18px;
    margin: 0;
    border: 1px solid var(--text-faint);
    border-radius: var(--radius-sm);
    background: transparent;
    appearance: none;
    cursor: inherit;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      border-color var(--duration-fast) var(--ease-out);
  }

  input::before {
    width: 9px;
    height: 5px;
    margin-top: -2px;
    border: solid var(--accent-contrast);
    border-width: 0 0 2px 2px;
    opacity: 0;
    rotate: -45deg;
    content: "";
  }

  input:checked {
    border-color: var(--accent);
    background: var(--accent);
  }

  input:checked::before {
    opacity: 1;
  }

  :global(label:hover) > input {
    border-color: var(--text);
  }

  input[aria-disabled]:not(:checked) {
    opacity: 0.4;
  }

  @media (forced-colors: active) {
    input {
      appearance: auto;
    }
  }
</style>
