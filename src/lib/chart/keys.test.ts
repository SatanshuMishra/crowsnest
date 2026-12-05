import { describe, expect, it } from "vitest";
import { keyAction, type KeyPress, type KeyState } from "./keys";

const idle: KeyState = { tool: "select", present: false, side: "ally" };

function press(key: string, patch: Partial<KeyPress> = {}): KeyPress {
  return { key, mod: false, shift: false, alt: false, ...patch };
}

describe("keyAction", () => {
  it("chooses a tool from its letter in either case", () => {
    expect(keyAction(press("a"), idle)).toEqual({ kind: "tool", tool: "arrow" });
    expect(keyAction(press("M", { shift: true }), idle)).toEqual({ kind: "tool", tool: "ruler" });
    expect(keyAction(press("h"), idle)).toEqual({ kind: "tool", tool: "pan" });
  });

  it("leaves Alt with a tool letter alone", () => {
    expect(keyAction(press("a", { alt: true }), idle)).toBeNull();
  });

  it("offers only the discussion tools while presenting", () => {
    const presenting: KeyState = { ...idle, present: true };
    expect(keyAction(press("k"), presenting)).toEqual({ kind: "tool", tool: "laser" });
    expect(keyAction(press("v"), presenting)).toEqual({ kind: "tool", tool: "select" });
    expect(keyAction(press("a"), presenting)).toBeNull();
    expect(keyAction(press("s"), presenting)).toBeNull();
  });

  it("changes class with 1 to 5 and swaps side with X while placing ships", () => {
    const placing: KeyState = { ...idle, tool: "ship", side: "ally" };
    expect(keyAction(press("3"), placing)).toEqual({ kind: "shipClass", cls: "bb" });
    expect(keyAction(press("5"), placing)).toEqual({ kind: "shipClass", cls: "ss" });
    expect(keyAction(press("x"), placing)).toEqual({ kind: "draftSide", side: "enemy" });
    expect(keyAction(press("x"), { ...placing, side: "enemy" })).toEqual({ kind: "draftSide", side: "ally" });
  });

  it("ignores class digits and X with any other tool", () => {
    expect(keyAction(press("3"), idle)).toBeNull();
    expect(keyAction(press("x"), idle)).toBeNull();
  });

  it("maps the Ctrl shortcuts and nothing else while Ctrl is held", () => {
    const ctrl = (key: string, shift = false) => keyAction(press(key, { mod: true, shift }), idle);
    expect(ctrl("z")).toEqual({ kind: "undo" });
    expect(ctrl("Z", true)).toEqual({ kind: "redo" });
    expect(ctrl("y")).toEqual({ kind: "redo" });
    expect(ctrl("c")).toEqual({ kind: "copy" });
    expect(ctrl("C", true)).toEqual({ kind: "copyImage" });
    expect(ctrl("x")).toEqual({ kind: "cut" });
    expect(ctrl("v")).toEqual({ kind: "paste" });
    expect(ctrl("d")).toEqual({ kind: "duplicate" });
    expect(ctrl("a")).toEqual({ kind: "selectAll" });
    expect(ctrl("n")).toEqual({ kind: "newPlan" });
    expect(ctrl("Enter")).toEqual({ kind: "nextPhase" });
    expect(ctrl("g")).toBeNull();
    expect(ctrl("Delete")).toBeNull();
  });

  it("nudges by a tenth of a kilometre, or a whole one with Shift", () => {
    expect(keyAction(press("ArrowLeft"), idle)).toEqual({ kind: "nudge", dx: -0.1, dy: 0 });
    expect(keyAction(press("ArrowDown", { shift: true }), idle)).toEqual({ kind: "nudge", dx: 0, dy: 1 });
  });

  it("turns pages with the side arrows while presenting and with Page Up and Page Down always", () => {
    const presenting: KeyState = { ...idle, present: true };
    expect(keyAction(press("ArrowRight"), presenting)).toEqual({ kind: "page", delta: 1 });
    expect(keyAction(press("ArrowLeft"), presenting)).toEqual({ kind: "page", delta: -1 });
    expect(keyAction(press("PageUp"), idle)).toEqual({ kind: "page", delta: -1 });
    expect(keyAction(press("PageDown"), idle)).toEqual({ kind: "page", delta: 1 });
  });

  it("toggles presenting with F and starts it with F5", () => {
    expect(keyAction(press("f"), idle)).toEqual({ kind: "present", on: true });
    expect(keyAction(press("F"), { ...idle, present: true })).toEqual({ kind: "present", on: false });
    expect(keyAction(press("F5"), idle)).toEqual({ kind: "present", on: true });
  });

  it("opens the board menu from Shift+F10 and the menu key but not from F10 alone", () => {
    expect(keyAction(press("F10", { shift: true }), idle)).toEqual({ kind: "boardMenu" });
    expect(keyAction(press("ContextMenu"), idle)).toEqual({ kind: "boardMenu" });
    expect(keyAction(press("F10"), idle)).toBeNull();
  });

  it("maps the view, layer and editing keys", () => {
    expect(keyAction(press("+"), idle)).toEqual({ kind: "zoom", factor: 1.25 });
    expect(keyAction(press("="), idle)).toEqual({ kind: "zoom", factor: 1.25 });
    expect(keyAction(press("-"), idle)).toEqual({ kind: "zoom", factor: 0.8 });
    expect(keyAction(press("!", { shift: true }), idle)).toEqual({ kind: "fit" });
    expect(keyAction(press("?", { shift: true }), idle)).toEqual({ kind: "shortcuts" });
    expect(keyAction(press("g"), idle)).toEqual({ kind: "layer", layer: "grid" });
    expect(keyAction(press("i"), idle)).toEqual({ kind: "layer", layer: "ink" });
    expect(keyAction(press("["), idle)).toEqual({ kind: "rotate", degrees: -15 });
    expect(keyAction(press("]"), idle)).toEqual({ kind: "rotate", degrees: 15 });
    expect(keyAction(press("Escape"), idle)).toEqual({ kind: "escape" });
    expect(keyAction(press("Enter"), idle)).toEqual({ kind: "finishPath" });
    expect(keyAction(press("Backspace"), idle)).toEqual({ kind: "deleteBack" });
    expect(keyAction(press("Delete"), idle)).toEqual({ kind: "delete" });
  });

  it("leaves Space to the board and unknown keys alone", () => {
    expect(keyAction(press(" "), idle)).toBeNull();
    expect(keyAction(press("q"), idle)).toBeNull();
    expect(keyAction(press("Tab"), idle)).toBeNull();
  });
});
