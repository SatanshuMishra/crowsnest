import type { IconName } from "../components/ui/Icon.svelte";
import type { View } from "./state.svelte";

export interface Place {
  view: View;
  name: string;
  icon: IconName;
}

export const PLACES: readonly Place[] = [
  { view: "log", name: "Ship log", icon: "ship" },
  { view: "chart", name: "Chart room", icon: "chart" },
  { view: "settings", name: "Settings", icon: "settings" },
];

const NUMBERED_VIEWS: readonly View[] = ["monitor", ...PLACES.map((place) => place.view)];

export interface PlaceKey {
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

export function viewForKey(event: PlaceKey): View | null {
  if (!event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) {
    return null;
  }
  return NUMBERED_VIEWS[Number(event.key) - 1] ?? null;
}

export function placeShortcut(view: View): string {
  return `Ctrl+${NUMBERED_VIEWS.indexOf(view) + 1}`;
}
