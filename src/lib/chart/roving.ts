export type Axis = "horizontal" | "vertical" | "both";

const FORWARD: Readonly<Record<Axis, readonly string[]>> = {
  horizontal: ["ArrowRight"],
  vertical: ["ArrowDown"],
  both: ["ArrowRight", "ArrowDown"],
};

const BACKWARD: Readonly<Record<Axis, readonly string[]>> = {
  horizontal: ["ArrowLeft"],
  vertical: ["ArrowUp"],
  both: ["ArrowLeft", "ArrowUp"],
};

export function steppedIndex(key: string, current: number, count: number, axis: Axis): number | null {
  if (count <= 0) return null;
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  if (FORWARD[axis].includes(key)) return (current + 1) % count;
  if (BACKWARD[axis].includes(key)) return (current - 1 + count) % count;
  return null;
}

export function focusStep(event: KeyboardEvent, items: readonly HTMLElement[], axis: Axis): HTMLElement | null {
  const active = document.activeElement;
  const current = items.findIndex((item) => item === active);
  const next = steppedIndex(event.key, Math.max(0, current), items.length, axis);
  const target = next === null ? undefined : items[next];
  if (!target) return null;
  event.preventDefault();
  event.stopPropagation();
  target.focus();
  return target;
}
