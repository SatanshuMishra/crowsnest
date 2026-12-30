import {
  columnGroups,
  placeColumn,
  placeGroup,
  toggleColumn,
  type ColumnGroup,
  type ColumnId,
  type StatColumn,
} from "./columns";

interface Drag {
  id: ColumnId;
  pointer: number;
  list: HTMLElement;
  order: ColumnId[];
}

export class ColumnMoves {
  readonly #columns: () => string[];
  readonly #onchange: (columns: string[]) => void;
  #drag = $state.raw<Drag | null>(null);
  announcement = $state("");

  constructor(columns: () => string[], onchange: (columns: string[]) => void) {
    this.#columns = columns;
    this.#onchange = onchange;
  }

  get groups(): ColumnGroup[] {
    return columnGroups(this.#drag?.order ?? this.#columns());
  }

  get lifted(): ColumnId | null {
    return this.#drag?.id ?? null;
  }

  column(group: ColumnGroup, column: StatColumn, position: number): void {
    if (position < 0 || position >= group.columns.length) {
      return;
    }
    this.#onchange(placeColumn(this.#columns(), column.id, position));
    this.announcement = `${column.name}, position ${position + 1} of ${group.columns.length}`;
  }

  group(group: ColumnGroup, position: number): void {
    const count = this.groups.length;
    if (position < 0 || position >= count) {
      return;
    }
    this.#onchange(placeGroup(this.#columns(), group.scope, position));
    this.announcement = `${group.label}, group ${position + 1} of ${count}`;
  }

  remove(column: StatColumn): void {
    const kept = toggleColumn(this.#columns(), column.id);
    if (kept.includes(column.id)) {
      return;
    }
    this.#onchange(kept);
    this.announcement = `${column.name} removed`;
  }

  lift = (event: PointerEvent, column: StatColumn): void => {
    const list = (event.currentTarget as HTMLElement).closest<HTMLElement>("ol");
    if (event.button !== 0 || !list) {
      return;
    }
    event.preventDefault();
    this.#drag = {
      id: column.id,
      pointer: event.pointerId,
      list,
      order: this.groups.flatMap((group) => group.columns.map((entry) => entry.id)),
    };
  };

  carry = (event: PointerEvent): void => {
    if (this.#drag?.pointer !== event.pointerId) {
      return;
    }
    if (event.buttons === 0) {
      this.drop(event);
      return;
    }
    const { list, order, id } = this.#drag;
    const box = list.getBoundingClientRect();
    const along = (event.clientY - box.top) / box.height;
    this.#drag = { ...this.#drag, order: placeColumn(order, id, Math.floor(along * list.children.length)) };
  };

  drop = (event: PointerEvent): void => {
    if (this.#drag?.pointer !== event.pointerId) {
      return;
    }
    const { order } = this.#drag;
    this.#drag = null;
    if (order.join() !== this.#columns().join()) {
      this.#onchange(order);
    }
  };

  cancel = (event: PointerEvent): void => {
    if (this.#drag?.pointer === event.pointerId) {
      this.#drag = null;
    }
  };
}
