import { describe, expect, it } from "vitest";
import { PLACES, placeShortcut, viewForKey } from "./places";

const ctrl = (key: string) => ({ key, ctrlKey: true, altKey: false, shiftKey: false, metaKey: false });

describe("viewForKey", () => {
  it.each([
    ["1", "monitor"],
    ["2", "log"],
    ["3", "chart"],
    ["4", "settings"],
  ])("opens a place with Ctrl+%s", (key, view) => {
    expect(viewForKey(ctrl(key))).toBe(view);
  });

  it.each([
    ["a digit past the last place", ctrl("5")],
    ["zero", ctrl("0")],
    ["a letter", ctrl("a")],
    ["the space bar", ctrl(" ")],
    ["a digit alone", { ...ctrl("1"), ctrlKey: false }],
    ["Ctrl+Shift", { ...ctrl("1"), shiftKey: true }],
    ["Ctrl+Alt, which types a character on some keyboards", { ...ctrl("2"), altKey: true }],
    ["Ctrl+Windows", { ...ctrl("1"), metaKey: true }],
  ])("ignores %s", (_, event) => {
    expect(viewForKey(event)).toBeNull();
  });
});

describe("placeShortcut", () => {
  it("names the keys that open each place", () => {
    for (const { view } of PLACES) {
      const [modifier, key] = placeShortcut(view).split("+");
      expect(modifier).toBe("Ctrl");
      expect(viewForKey(ctrl(key ?? ""))).toBe(view);
    }
  });
});
