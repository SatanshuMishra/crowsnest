import { MAX_COLUMNS, chosenColumns, presetOf } from "./columns";
import { app } from "./state.svelte";
import type { Settings } from "./types";

const NUDGE_MS = 1600;

export class ColumnChoice {
  readonly #settings: () => Settings;
  #nudgeTimer: ReturnType<typeof setTimeout> | undefined;
  nudged = $state(false);
  trial = $state.raw<readonly string[] | null>(null);

  constructor(settings: () => Settings) {
    this.#settings = settings;
  }

  get columns(): string[] {
    return chosenColumns(this.#settings().columns);
  }

  get own(): string[] | null {
    const own = this.#settings().ownColumns;
    return own.length === 0 ? null : chosenColumns(own);
  }

  get shown(): Settings {
    const settings = this.#settings();
    return this.trial === null ? settings : { ...settings, columns: [...this.trial] };
  }

  get full(): boolean {
    return this.columns.length >= MAX_COLUMNS;
  }

  apply = (columns: string[]): void => {
    const { ownColumns } = this.#settings();
    this.trial = null;
    void app.update({ columns, ownColumns: presetOf(columns) === null ? columns : ownColumns });
  };

  tryOut = (columns: readonly string[] | null): void => {
    this.trial = columns;
  };

  nudge = (): void => {
    clearTimeout(this.#nudgeTimer);
    this.nudged = true;
    this.#nudgeTimer = setTimeout(() => {
      this.nudged = false;
    }, NUDGE_MS);
  };
}
