export interface DropAttempt {
  readonly defaultPrevented: boolean;
  readonly dataTransfer: Pick<DataTransfer, "types" | "dropEffect"> | null;
  preventDefault(): void;
}

const NAVIGATING_TYPES = ["Files", "text/uri-list"];

export function opensOutsideTheApp(attempt: DropAttempt): boolean {
  const types = attempt.dataTransfer?.types ?? [];
  return !attempt.defaultPrevented && NAVIGATING_TYPES.some((type) => types.includes(type));
}

export function refuseOutsideDrop(attempt: DropAttempt): void {
  if (!opensOutsideTheApp(attempt)) return;
  attempt.preventDefault();
  if (attempt.dataTransfer) attempt.dataTransfer.dropEffect = "none";
}

const isDropAttempt = (event: Event): event is Event & DropAttempt => "dataTransfer" in event;

function onDrag(event: Event): void {
  if (isDropAttempt(event)) refuseOutsideDrop(event);
}

export function keepOutsideDrops(target: EventTarget): () => void {
  target.addEventListener("dragover", onDrag);
  target.addEventListener("drop", onDrag);
  return () => {
    target.removeEventListener("dragover", onDrag);
    target.removeEventListener("drop", onDrag);
  };
}
