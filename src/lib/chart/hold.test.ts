import { describe, expect, it } from "vitest";
import { BOARD_HELD_MESSAGE, BoardHold, boardStage, type SceneStore, type SceneTools, type SceneView } from "./hold";
import type { Ruler } from "./render";
import type { ChartUi } from "./store.svelte";

type SceneUi = Pick<ChartUi, "planId" | "pageId" | "selection">;

const PLAYER_VIEW = { x: 140, y: -60, k: 2.4 };
const FITTED_VIEW = { x: 32, y: 0, k: 0.9 };
const PLAYER_RULERS: Ruler[] = [
  { a: [100, 100], b: [300, 260], knots: null },
  { a: [420, 80], b: [420, 500], knots: 30 },
];

function board() {
  const store: SceneStore & { ui: SceneUi } = {
    ui: { planId: "north", pageId: "north-spawn", selection: ["dd-1", "dd-2"] },
    setUi(patch) {
      store.ui = { ...store.ui, ...patch };
    },
  };
  const scene: SceneView = { view: PLAYER_VIEW, fitK: 1.1, fitted: false };
  const tools: SceneTools & { rulers: Ruler[] } = {
    rulers: PLAYER_RULERS,
    setRulers(rulers) {
      tools.rulers = rulers;
    },
  };
  const placeChanged = (): void => {
    scene.view = FITTED_VIEW;
    scene.fitK = 0.9;
    scene.fitted = true;
    tools.rulers = [];
  };
  const hold = new BoardHold(boardStage(store, scene, tools, placeChanged));
  const showPage = (planId: string, pageId: string): void => {
    store.setUi({ planId, pageId, selection: [] });
    placeChanged();
  };
  return { store, scene, tools, hold, showPage };
}

describe("BoardHold", () => {
  it("puts the player’s plan, page, selection, view and rulers back after the pictures, even though the board refits on the way back", async () => {
    const { store, scene, tools, hold, showPage } = board();
    const shown = await hold.during(async () => {
      showPage("south", "south-spawn");
      showPage("cap", "cap-spawn");
      return store.ui.planId;
    });
    expect(shown).toBe("cap");
    expect(store.ui).toEqual({ planId: "north", pageId: "north-spawn", selection: ["dd-1", "dd-2"] });
    expect(scene).toEqual({ view: PLAYER_VIEW, fitK: 1.1, fitted: false });
    expect(tools.rulers).toEqual(PLAYER_RULERS);
  });

  it("puts everything back when a picture fails part way", async () => {
    const { store, scene, tools, hold, showPage } = board();
    await expect(
      hold.during(async () => {
        showPage("south", "south-spawn");
        throw new Error("The picture could not be made.");
      }),
    ).rejects.toThrow("The picture could not be made.");
    expect(store.ui.planId).toBe("north");
    expect(scene.view).toEqual(PLAYER_VIEW);
    expect(tools.rulers).toEqual(PLAYER_RULERS);
    expect(hold.held).toBe(false);
  });

  it("refuses a second export while one runs, and frees the board when the first ends", async () => {
    const { store, hold, showPage } = board();
    let finish: () => void = () => undefined;
    const first = hold.during(
      () =>
        new Promise<void>((resolve) => {
          showPage("south", "south-spawn");
          finish = resolve;
        }),
    );
    expect(hold.held).toBe(true);
    await expect(hold.during(async () => showPage("cap", "cap-spawn"))).rejects.toThrow(BOARD_HELD_MESSAGE);
    expect(store.ui.planId).toBe("south");
    finish();
    await first;
    expect(hold.held).toBe(false);
    expect(store.ui.planId).toBe("north");
    await expect(hold.during(async () => "again")).resolves.toBe("again");
  });
});
