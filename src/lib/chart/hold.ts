import type { BoardView } from "./board.svelte";
import type { Ruler } from "./render";
import type { ChartUi } from "./store.svelte";

export const BOARD_HELD_MESSAGE = "Crowsnest is still making pictures. Try again when they are done.";

export interface Stage<Scene> {
  snapshot(): Scene;
  restore(scene: Scene): void;
}

export interface BoardScene {
  planId: string | null;
  pageId: string | null;
  selection: string[];
  view: BoardView;
  fitK: number;
  fitted: boolean;
  rulers: Ruler[];
}

export interface SceneStore {
  readonly ui: Pick<ChartUi, "planId" | "pageId" | "selection">;
  setUi(patch: Partial<ChartUi>): void;
}

export interface SceneView {
  view: BoardView;
  fitK: number;
  fitted: boolean;
}

export interface SceneTools {
  readonly rulers: Ruler[];
  setRulers(rulers: Ruler[]): void;
}

export function boardStage(store: SceneStore, scene: SceneView, tools: SceneTools, settle: () => void): Stage<BoardScene> {
  return {
    snapshot: () => ({
      planId: store.ui.planId,
      pageId: store.ui.pageId,
      selection: store.ui.selection,
      view: scene.view,
      fitK: scene.fitK,
      fitted: scene.fitted,
      rulers: tools.rulers,
    }),
    restore: (kept) => {
      store.setUi({ planId: kept.planId, pageId: kept.pageId, selection: kept.selection });
      settle();
      scene.view = kept.view;
      scene.fitK = kept.fitK;
      scene.fitted = kept.fitted;
      tools.setRulers(kept.rulers);
    },
  };
}

export class BoardHold<Scene> {
  readonly #stage: Stage<Scene>;
  #held = false;

  constructor(stage: Stage<Scene>) {
    this.#stage = stage;
  }

  get held(): boolean {
    return this.#held;
  }

  async during<T>(run: () => Promise<T>): Promise<T> {
    if (this.#held) throw new Error(BOARD_HELD_MESSAGE);
    this.#held = true;
    const kept = this.#stage.snapshot();
    try {
      return await run();
    } finally {
      this.#stage.restore(kept);
      this.#held = false;
    }
  }
}
