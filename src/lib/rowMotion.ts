const DURATION_MS = 200;
const EASING = "cubic-bezier(0.2, 0.8, 0.2, 1)";

export interface SettledRows {
  tops: ReadonlyMap<string, number>;
  focused: HTMLElement | null;
}

export const NO_ROWS: SettledRows = { tops: new Map(), focused: null };

function keyedRows(body: HTMLElement): HTMLElement[] {
  return Array.from(body.querySelectorAll<HTMLElement>(":scope > [data-row]"));
}

function rowTops(body: HTMLElement): ReadonlyMap<string, number> {
  const origin = body.getBoundingClientRect().top;
  return new Map(keyedRows(body).map((row) => [row.dataset.row ?? "", row.getBoundingClientRect().top - origin]));
}

export function settledRows(body: HTMLElement): SettledRows {
  const active = document.activeElement;
  return { tops: rowTops(body), focused: active instanceof HTMLElement && body.contains(active) ? active : null };
}

export function slideRows(body: HTMLElement, before: SettledRows): void {
  if (before.focused?.isConnected && document.activeElement !== before.focused) {
    before.focused.focus({ preventScroll: true });
  }
  if (before.tops.size === 0 || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    return;
  }
  const after = rowTops(body);
  for (const row of keyedRows(body)) {
    const key = row.dataset.row ?? "";
    const offset = (before.tops.get(key) ?? after.get(key) ?? 0) - (after.get(key) ?? 0);
    if (Math.abs(offset) >= 1) {
      row.animate([{ transform: `translateY(${offset}px)` }, { transform: "none" }], {
        duration: DURATION_MS,
        easing: EASING,
      });
    }
  }
}
