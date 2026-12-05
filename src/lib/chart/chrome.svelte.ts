import { fit } from "./board.svelte";
import { chart, type ChartPanels } from "./store.svelte";
import type { Point } from "./types";

class ChartChrome {
  renaming = $state<string | null>(null);
}

export const chrome = new ChartChrome();

export function startRename(id: string): void {
  chrome.renaming = id;
  if (!chart.ui.panels.library) chart.setUi({ panels: { ...chart.ui.panels, library: true } });
}

export function stopRename(): void {
  chrome.renaming = null;
}

export function togglePanel(name: keyof ChartPanels): void {
  chart.setUi({ panels: { ...chart.ui.panels, [name]: !chart.ui.panels[name] } });
}

export function setPresent(on: boolean): void {
  chart.setUi(on ? { present: true, selection: [] } : { present: false });
  requestAnimationFrame(() => fit(true));
}

export function belowOf(element: Element): Point {
  const rect = element.getBoundingClientRect();
  return [rect.left, rect.bottom];
}
